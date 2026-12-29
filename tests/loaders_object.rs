//! Live Object3D.toJSON → ObjectLoader at 5f610f5, tools/object_loader_reference.mjs.
#[path = "loaders_object/images.rs"]
mod images;

use serde_json::{json, Value};
use std::{cell::RefCell, rc::Rc};
use three_rs::core::ObjectRef;
use three_rs::loaders::{GltfCamera, Loader, LoadingManager, ObjectLoader};
use three_rs::math::{ColorSpace, EulerOrder};
use three_rs::nodes::TextureSource;
use three_rs::objects::Background;
use three_rs::Error;

// Decimal JSON, trigonometry and parent/child matrix products accumulate rounding.
const MATRIX_TOLERANCE: f64 = 1e-12;

fn fixture() -> Value {
    serde_json::from_str(include_str!("fixtures/loaders/object.json")).unwrap()
}

#[test]
fn scene_graph_matches_vendor_world_matrices() {
    let reference = fixture();
    let loaded = ObjectLoader::new().parse(&reference["input"]).unwrap();
    let scene = loaded.scene.as_ref().unwrap();
    assert!(ObjectRef::ptr_eq(&loaded.root, &scene.node));
    let Some(Background::Color(c)) = &scene.background else {
        panic!("background")
    };
    assert_eq!(c.get_hex(ColorSpace::Srgb), 0x335577);
    loaded.root.update_matrix_world(true);
    let world = reference["world"].as_object().unwrap();
    assert_eq!(loaded.objects.len(), world.len());
    for (uuid, expected) in world {
        let object = loaded.objects[uuid].borrow();
        for (actual, want) in object
            .matrix_world
            .elements
            .iter()
            .zip(expected.as_array().unwrap())
        {
            assert!(
                (actual - want.as_f64().unwrap()).abs() < MATRIX_TOLERANCE,
                "{uuid}"
            );
        }
    }
    let group = loaded.objects["group"].borrow();
    assert!(group.is_group);
    assert_eq!(group.layers.mask, u32::MAX);
    assert_eq!(group.user_data["label"], "fixture");
    assert!(ObjectRef::ptr_eq(&group.children[0], &loaded.objects["a"]));
    let a = loaded.objects["a"].borrow();
    assert_eq!(a.name, "first");
    assert!(a.cast_shadow && a.receive_shadow);
    assert_eq!(a.layers.mask, 32);
    let b = loaded.objects["b"].borrow();
    assert!(!b.matrix_auto_update && !b.visible && !b.frustum_culled);
    assert_eq!(b.position.to_array(), [0.; 3]);
    assert_eq!(b.render_order, 2.);
    assert_eq!(b.layers.mask, (1 << 31) | 1);
    assert_eq!(
        a.geometry().unwrap().position().unwrap().count() as u64,
        reference["vertices"]
    );
    assert_eq!(
        loaded.geometries["triangle"].get_index().unwrap().count(),
        3
    );
}

#[test]
fn first_material_wins_and_slot_order_preserves_shared_handles() {
    let loaded = ObjectLoader::new().parse(&fixture()["input"]).unwrap();
    assert_eq!(loaded.materials.len(), 2);
    let paint = &loaded.materials["paint"];
    let basic = &loaded.materials["basic"];
    let slots = &loaded.mesh_materials["b"];
    assert_eq!(slots.len(), 3);
    assert!(Rc::ptr_eq(&slots[0], basic));
    assert!(Rc::ptr_eq(&slots[2], basic));
    assert!(Rc::ptr_eq(&slots[1], paint));
    for id in ["a", "c"] {
        assert!(Rc::ptr_eq(&loaded.mesh_materials[id][0], paint));
    }
    let TextureSource::Texture2D(pixel) = &loaded.textures["pixel"] else {
        panic!("texture")
    };
    assert_eq!(
        pixel.borrow().data.as_deref(),
        Some([255, 128, 0, 255].as_slice())
    );
    let b = loaded.objects["b"].borrow();
    let mesh = b.mesh().unwrap();
    assert!(Rc::ptr_eq(&mesh.geometry, &loaded.geometries["box"]));
    assert!(Rc::ptr_eq(
        &mesh.geometry,
        loaded.objects["a"].borrow().geometry().unwrap()
    ));
    assert_eq!(mesh.materials.len(), slots.len());
    for (snapshot, source) in mesh.materials.iter().zip(slots) {
        assert_eq!(snapshot.kind, source.material.kind);
        assert_eq!(snapshot.map.as_ref().unwrap().id(), pixel.id());
    }
    // Mesh stores owned material values, so edits do not propagate.
    loaded.objects["a"]
        .borrow_mut()
        .mesh_mut()
        .unwrap()
        .material
        .as_mut()
        .unwrap()
        .roughness = 0.9;
    assert_eq!(mesh.materials[1].roughness, 0.3);
    assert_eq!(paint.material.roughness, 0.3);
}

#[test]
fn texture_channels_follow_the_available_uv_accessors() {
    let mut document = fixture()["input"].take();
    for channel in [2, 3] {
        document["textures"][0]["channel"] = json!(channel);
        let loaded = ObjectLoader::new().parse(&document).unwrap();
        let TextureSource::Texture2D(pixel) = &loaded.textures["pixel"] else {
            panic!("texture")
        };
        assert_eq!(pixel.channel(), channel);
    }
}

#[test]
fn cameras_lights_and_shadow_targets() {
    let reference = fixture();
    let loaded = ObjectLoader::new().parse(&reference["input"]).unwrap();
    let GltfCamera::Perspective(eye) = &loaded.cameras["eye"] else {
        panic!("eye")
    };
    assert!(ObjectRef::ptr_eq(&eye.node, &loaded.objects["eye"]));
    assert_eq!((eye.fov, eye.aspect, eye.zoom), (65., 0.75, 2.));
    let projection: [f64; 16] = serde_json::from_value(reference["projection"].clone()).unwrap();
    for (actual, expected) in eye.projection_matrix.elements.iter().zip(projection) {
        assert!((actual - expected).abs() < MATRIX_TOLERANCE);
    }
    let GltfCamera::Orthographic(ortho) = &loaded.cameras["ortho"] else {
        panic!("ortho")
    };
    assert_eq!((ortho.left, ortho.top), (-4., 3.));
    let sun = loaded.objects["sun"].borrow();
    let light = sun.light().unwrap();
    assert!(ObjectRef::ptr_eq(
        light.target.as_ref().unwrap(),
        &loaded.objects["a"]
    ));
    assert_eq!(light.shadow.as_ref().unwrap().bias, -0.01);
    assert_eq!(light.light.intensity, 3.);
    let point = loaded.objects["point"].borrow();
    let p = point.light().unwrap();
    assert_eq!((p.distance, p.decay), (8., 1.));
}

#[test]
fn component_transforms_and_forward_reference() {
    let loaded = ObjectLoader::new()
        .parse(&json!({"object":{
            "uuid":"root","type":"Group","children":[
                {"uuid":"light","type":"SpotLight","target":"child"},
                {"uuid":"child","type":"Object3D","layers":2147483648u32,"position":[2,3,4],"rotation":[1,2,3,"ZXY"],
                 "quaternion":[0,0,0,1],"scale":[1,2,3],"up":[0,0,1]}
            ]
        }}))
        .unwrap();
    assert!(loaded.scene.is_none());
    let child = loaded.objects["child"].borrow();
    assert_eq!(child.layers.mask, 1 << 31);
    assert_eq!(child.position.to_array(), [2., 3., 4.]);
    assert_eq!(child.rotation.order, EulerOrder::ZXY);
    assert_eq!(child.quaternion.to_array(), [0., 0., 0., 1.]);
    assert_eq!(child.scale.to_array(), [1., 2., 3.]);
    assert_eq!(child.up.to_array(), [0., 0., 1.]);
    let light = loaded.objects["light"].borrow();
    assert!(ObjectRef::ptr_eq(
        light.light().unwrap().target.as_ref().unwrap(),
        &loaded.objects["child"]
    ));
}

#[test]
fn malformed_or_unsupported_documents_fail() {
    let loader = ObjectLoader::new();
    for (path, value) in [
        ("/object/type", json!("SkinnedMesh")),
        ("/object/children/0/children/0/geometry", json!("missing")),
        ("/object/children/0/children/1/material", json!(["missing"])),
        ("/object/children/0/children/1/material", json!([])),
        ("/object/children/0/layers", json!(i64::MIN)),
        ("/object/children/0/matrix", json!([1, 2])),
        ("/object/children/0/uuid", json!("scene")),
        ("/object/children/1/near", json!(-1)),
        ("/object/children/3/target", json!("scene")),
        ("/materials/0/type", json!("Unknown")),
        ("/geometries/0/type", json!("UnknownGeometry")),
        ("/geometries/0/widthSegments", json!(u32::MAX)),
        ("/geometries/1/data/attributes/position/itemSize", json!(0)),
        ("/geometries/1/data/index/array/0", json!(3)),
        ("/images/0/url", json!(["cube.png"])),
        ("/images/0/url/height", json!(u32::MAX)),
        ("/textures/0/channel", json!(4)),
        ("/textures/0/image", json!("missing")),
        ("/object/children", Value::Null),
    ] {
        let mut document = fixture()["input"].take();
        *document.pointer_mut(path).unwrap() = value;
        assert!(loader.parse(&document).is_err(), "{path}");
    }
    for gauge in [0., -1., f64::from_bits(1), f64::MIN_POSITIVE] {
        let camera = json!({"object":{"type":"PerspectiveCamera","uuid":"eye",
            "filmGauge":gauge,"aspect":0.25,"filmOffset":1}});
        assert!(matches!(loader.parse(&camera), Err(Error::Object { .. })));
    }
    let mut instanced = fixture()["input"].take();
    instanced["geometries"][1]["isInstancedBufferGeometry"] = json!(true);
    assert!(loader.parse(&instanced).is_err());
    assert!(loader.parse(&json!({})).is_err());
}

#[test]
fn managed_load_counts_only_the_document() {
    let manager = LoadingManager::new();
    let log = Rc::new(RefCell::new(Vec::new()));
    let events = log.clone();
    manager.set_on_progress(move |_, loaded, total| events.borrow_mut().push((loaded, total)));
    let dir = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("object");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("scene.json"), fixture()["input"].to_string()).unwrap();
    let mut document = json!({"object":{"type":"Group","uuid":"group"}});
    std::fs::write(dir.join("invalid.json"), document.to_string()).unwrap();
    document["metadata"] = json!({"type":"Geometry"});
    std::fs::write(dir.join("geometry.json"), document.to_string()).unwrap();
    let loader = ObjectLoader::new().with_manager(manager).set_path(dir);
    loader.load("scene.json").unwrap();
    assert!(matches!(
        loader.load("invalid.json"),
        Err(Error::Object { .. })
    ));
    assert!(matches!(
        loader.load("geometry.json"),
        Err(Error::Object { .. })
    ));
    assert_eq!(*log.borrow(), [(1, 1), (2, 2), (3, 3)]);
}
