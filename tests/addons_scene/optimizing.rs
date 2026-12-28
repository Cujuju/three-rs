//! `SceneOptimizer`.

use std::rc::Rc;

use three_rs::addons::scene_optimizer::SceneOptimizer;
use three_rs::geometries::{box_geometry, box_geometry_default, sphere_geometry};
use three_rs::materials::MeshBasicNodeMaterial;
use three_rs::math::CoordinateSystem;
use three_rs::objects::{BatchCamera, Group, Mesh, Scene};
use three_rs::textures::Texture;
use three_rs::{BufferGeometry, Color, Matrix4, Object3D, ObjectRef};

use crate::{assert_close, assert_tree, reference, EXACT, F32};

fn group(name: &str, parent: &ObjectRef) -> ObjectRef {
    let group = Group::new();
    group.borrow_mut().name = name.into();
    parent.add(&group);
    group
}

fn add(
    parent: &ObjectRef,
    name: &str,
    geometry: BufferGeometry,
    material: impl Into<Option<MeshBasicNodeMaterial>>,
    position: [f64; 3],
) {
    let mesh = Mesh::new(Rc::new(geometry), material);
    {
        let mut mesh = mesh.borrow_mut();
        mesh.name = name.into();
        let [x, y, z] = position;
        mesh.position.set(x, y, z);
    }
    parent.add(&mesh);
}

fn standard(hex: u32) -> MeshBasicNodeMaterial {
    MeshBasicNodeMaterial::standard(Color::from_hex(hex), 1.0, 0.0)
}

#[test]
fn to_batched_mesh_matches_three_js() {
    let Some(expected) = reference("optimizer") else {
        return;
    };
    let scene = Scene::new();
    let outer = group("outer", &scene.node);
    outer.borrow_mut().position.set(1.0, 0.0, 0.0);
    outer.borrow_mut().set_rotation(0.0, 0.5, 0.0);
    let inner = group("inner", &outer);
    inner.borrow_mut().scale.set(2.0, 2.0, 2.0);
    let empty = group("empty", &scene.node);
    empty.add(&Object3D::new_node());

    let cube = box_geometry_default;
    let root = &scene.node;
    add(&outer, "red", cube(), standard(0xff0000), [1.0, 0.0, 0.0]);
    add(&inner, "green", cube(), standard(0x00ff00), [0.0, 1.0, 0.0]);
    let sphere = sphere_geometry(1.0, 4, 3);
    add(&inner, "blue", sphere, standard(0x0000ff), [0.0, 0.0, 1.0]);
    let mut rough = standard(0xffffff);
    rough.roughness = 0.25;
    add(root, "rough", cube(), rough, [5.0, 0.0, 0.0]);
    let mut mapped = standard(0xffffff);
    mapped.map = Some(Texture::new(1, 1, None));
    let wide = || box_geometry(2.0, 1.0, 1.0, 1, 1, 1);
    add(root, "mapped1", wide(), mapped.clone(), [0.0, 0.0, 1.0]);
    add(root, "mapped2", wide(), mapped, [0.0, 0.0, 2.0]);

    let mut relief = standard(0xffffff);
    relief.displacement_map = Some(Texture::new(1, 1, None));
    add(root, "relief1", cube(), relief.clone(), [1.0, 0.0, 0.0]);
    add(root, "relief2", cube(), relief.clone(), [2.0, 0.0, 0.0]);
    relief.displacement_map = Some(Texture::new(1, 1, None));
    add(root, "otherRelief", cube(), relief, [3.0, 0.0, 0.0]);

    add(root, "bare1", cube(), None, [1.0, 0.0, 0.0]);
    add(root, "bare2", cube(), None, [2.0, 0.0, 0.0]);

    SceneOptimizer::new(root)
        .to_batched_mesh()
        .expect("every mesh can be batched");
    root.update_matrix_world(true);
    assert_tree("scene", root, &expected["tree"]);

    let mut batches = Vec::new();
    root.traverse(&mut |node| {
        if node.borrow().payload.batched_mesh().is_some() {
            batches.push(node.clone());
        }
    });
    let expected = expected["batches"].as_array().expect("a list of batches");
    assert_eq!(batches.len(), expected.len());
    for (node, expected) in batches.iter().zip(expected) {
        let mut object = node.borrow_mut();
        let batch = object.payload.batched_mesh_mut().expect("a batch");

        // Unculled and unsorted, the draws are the instances in order.
        batch.per_object_frustum_culled = false;
        batch.sort_objects = false;
        let camera = BatchCamera {
            projection_matrix: Matrix4::identity(),
            matrix_world_inverse: Matrix4::identity(),
            matrix_world: Matrix4::identity(),
            coordinate_system: CoordinateSystem::WebGpu,
            far: 1.0,
        };
        batch.on_before_render(&Matrix4::identity(), &camera);
        let draws = batch.sub_draws();

        let instances = expected["instances"].as_array().expect("instances");
        assert_eq!(batch.instance_count(), instances.len());
        let colors = batch.batch_entry().colors.expect("instance colours");
        let colors = colors.with_f32(<[f32]>::to_vec);
        for (i, expected) in instances.iter().enumerate() {
            let matrix = batch.matrix_at(i).elements;
            assert_close("matrix", matrix, &expected["matrix"], F32);
            let color = colors[i * 4..][..3].iter().copied().map(f64::from);
            assert_close("color", color, &expected["color"], EXACT);
            let draw = [draws[i].first_index, draws[i].index_count].map(f64::from);
            let range = expected["range"].as_array().expect("a range");
            assert_close("draw", draw, &serde_json::json!(range[2..]), EXACT);
        }
        let geometry = batch.geometry();
        let position = geometry.position().expect("positions").array();
        let position = position.iter().copied().map(f64::from);
        assert_close("position", position, &expected["position"], F32);
        let index = geometry.index.as_ref().expect("an index");
        let index = (0..index.count()).map(|i| index.get_x(i));
        assert_close("index", index, &expected["index"], EXACT);
    }
}

#[test]
fn a_scene_that_cannot_be_batched_is_left_alone() {
    let scene = Scene::new();
    group("empty", &scene.node);
    let cube = box_geometry_default;
    add(&scene.node, "a", cube(), standard(0), [0.0; 3]);
    add(&scene.node, "b", cube(), standard(0), [0.0; 3]);
    let non_indexed = cube().to_non_indexed();
    add(&scene.node, "c", non_indexed, standard(0), [0.0; 3]);

    let error = SceneOptimizer::new(&scene.node).to_batched_mesh();
    let error = error.expect_err("one mesh has no index").to_string();
    assert!(error.contains("\"c\""), "{error}");
    assert_eq!(scene.node.children().len(), 4);
}
