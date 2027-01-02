//! `ObjectLoader` over the file `webgpu_materials_lightmap` loads, and over
//! small documents for what that file has none of. No GPU.

use std::rc::Rc;

use serde_json::{json, Value};
use three_rs::lights::ShadowCamera;
use three_rs::loaders::ObjectLoader;
use three_rs::materials::{Blending, DepthFunc, Side};
use three_rs::math::{EulerOrder, Vector2, Vector3};
use three_rs::testing::three_js_dir;
use three_rs::textures::{TextureType, Wrapping};
use three_rs::{
    Color, Error, MaterialKind, MeshBasicNodeMaterial, MinFilter, Payload, TextureFilter,
};

/// The document `Object3D.toJSON()` writes around `object`.
fn document(object: Value) -> Value {
    json!({
        "metadata": { "version": 4.7, "type": "Object" },
        "geometries": [{ "uuid": "g", "type": "PlaneGeometry", "width": 2, "height": 4 }],
        "materials": [{ "uuid": "m", "type": "MeshBasicMaterial", "color": 0xff0000 }],
        "object": object,
    })
}

/// The material a one-mesh document gives its mesh.
fn material(material: Value) -> Result<MeshBasicNodeMaterial, Error> {
    let mut json = document(json!({ "type": "Mesh", "geometry": "g", "material": "m" }));
    json["materials"][0] = material;
    json["materials"][0]["uuid"] = "m".into();
    let object = ObjectLoader::new().parse(&json)?;
    let object = object.borrow();
    let Payload::Mesh(mesh) = &object.payload else {
        panic!("a Mesh");
    };
    Ok(mesh.material.clone().expect("one material"))
}

/// The `what` of the error parsing `json` ends in.
fn rejected(json: &Value) -> &'static str {
    match ObjectLoader::new().parse(json) {
        Err(Error::UnsupportedFormat { what, .. }) => what,
        Err(other) => panic!("another error: {other}"),
        Ok(_) => panic!("parsed: {json}"),
    }
}

#[test]
fn the_lightmap_page_s_file() {
    let object = ObjectLoader::new()
        .load(three_js_dir().join("examples/models/json/lightmap/lightmap.json"))
        .expect("lightmap.json loads");
    let object = object.borrow();

    // The JSON has a matrix, decomposed into the three.
    assert_eq!(object.scale, Vector3::new(100.0, 100.0, 100.0));
    assert_eq!(object.position, Vector3::new(0.0, 0.0, 0.0));
    assert_eq!(object.layers.mask, 1);
    assert!(object.children.is_empty());

    let Payload::Mesh(mesh) = &object.payload else {
        panic!("a Mesh");
    };
    let groups: Vec<_> = mesh
        .geometry
        .groups
        .iter()
        .map(|g| (g.start, g.count, g.material_index))
        .collect();
    assert_eq!(groups, [(0, 36, 0), (36, 6, 1), (42, 36, 2)]);
    for name in ["position", "normal", "uv", "uv1"] {
        assert!(mesh.geometry.get_attribute(name).is_some(), "{name}");
    }

    assert!(mesh.material.is_none());
    assert_eq!(mesh.materials.len(), 3);
    for m in &mesh.materials {
        assert_eq!(m.kind, MaterialKind::Phong);
        assert_eq!(m.specular, Color::from_hex(4802889));
        assert_eq!(m.emissive, Color::from_hex(0));
        assert_eq!(m.shininess, 100.0);
        assert_eq!(m.light_map_intensity, 2.5);
        assert_eq!(m.bump_scale, 2.0);
        assert_eq!(m.depth_func, DepthFunc::LessEqual);
        assert!(m.depth_test && m.depth_write);

        let light_map = m.light_map.as_ref().expect("a light map");
        assert_eq!(light_map.channel(), 1);
        assert_eq!(
            light_map.wrapping(),
            (Wrapping::ClampToEdge, Wrapping::ClampToEdge)
        );
        assert_eq!(
            light_map.id(),
            mesh.materials[0].light_map.as_ref().unwrap().id()
        );

        // The JSON names one texture twice, and it is one texture.
        let bump_map = m.bump_map.as_ref().expect("a bump map");
        assert_eq!(bump_map.id(), m.specular_map.as_ref().unwrap().id());
        assert_eq!(bump_map.channel(), 0);
        assert_eq!(bump_map.wrapping(), (Wrapping::Repeat, Wrapping::Repeat));
        let inner = bump_map.borrow();
        assert_eq!(inner.anisotropy, 4);
        assert_eq!(inner.min_filter, MinFilter::LinearMipmapLinear);
        assert_eq!(inner.mag_filter, TextureFilter::Linear);
        assert!(inner.flip_y);
    }
    assert_eq!(mesh.materials[0].color, Color::from_hex(13723725));
}

#[test]
fn a_file_without_object_metadata_is_refused() {
    for json in [
        r#"{ "object": { "type": "Group" } }"#,
        r#"{ "metadata": { "type": "Geometry" } }"#,
    ] {
        let path = std::path::Path::new(env!("CARGO_TARGET_TMPDIR"))
            .join(format!("object_loader_{}.json", json.len()));
        std::fs::write(&path, json).expect("the target directory is writable");
        assert!(matches!(
            ObjectLoader::new().load(&path),
            Err(Error::UnsupportedFormat { .. })
        ));
    }
}

#[test]
fn a_tree_keeps_its_transforms_and_flags() {
    let object = ObjectLoader::new()
        .parse(&document(json!({
            "type": "Group",
            "name": "root",
            "position": [1, 2, 3],
            "rotation": [0.1, 0.2, 0.3, "ZYX"],
            "scale": [2, 2, 2],
            "userData": { "tag": 7 },
            "children": [
                {
                    "type": "Mesh", "geometry": "g", "material": "m", "name": "a",
                    "castShadow": true, "receiveShadow": true, "visible": false,
                    "frustumCulled": false, "renderOrder": 5, "layers": -1,
                    "static": true,
                },
                { "type": "Mesh", "geometry": "g", "material": "m", "quaternion": [0, 1, 0, 0] },
                { "matrix": [1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 7, 8, 9, 1],
                  "matrixAutoUpdate": false },
                // Twice the size around ( 1, 0, 0 ), which goes to ( 9, 8, 9 ).
                { "matrix": [2, 0, 0, 0, 0, 2, 0, 0, 0, 0, 2, 0, 7, 8, 9, 1],
                  "pivot": [1, 0, 0] },
            ],
        })))
        .expect("the tree parses");
    let root = object.borrow();
    assert_eq!((root.name.as_str(), root.is_group), ("root", true));
    assert_eq!(root.position, Vector3::new(1.0, 2.0, 3.0));
    assert_eq!(root.rotation.order, EulerOrder::ZYX);
    let mut expected = three_rs::Quaternion::default();
    expected.set_from_euler(&root.rotation);
    assert_eq!(root.quaternion, expected);
    assert_eq!(root.user_data["tag"], 7);

    let a = root.children[0].borrow();
    assert!(a.cast_shadow && a.receive_shadow && !a.visible && !a.frustum_culled);
    assert_eq!((a.render_order, a.layers.mask), (5.0, u32::MAX));
    assert!(a.is_static && !root.is_static);
    let b = root.children[1].borrow();
    let mut half_turn = three_rs::Euler::default();
    half_turn.set_from_quaternion(&b.quaternion, EulerOrder::XYZ);
    assert_eq!((b.quaternion.y, b.rotation), (1.0, half_turn));
    let (Payload::Mesh(a), Payload::Mesh(b)) = (&a.payload, &b.payload) else {
        panic!("two meshes");
    };
    assert!(Rc::ptr_eq(&a.geometry, &b.geometry));

    let d = root.children[3].borrow();
    assert_eq!(d.pivot, Some(Vector3::new(1.0, 0.0, 0.0)));
    assert_eq!(d.position, Vector3::new(8.0, 8.0, 9.0));

    // With `matrixAutoUpdate` off the matrix is what counts, and stays as is.
    let c = root.children[2].borrow();
    assert!(!c.matrix_auto_update);
    assert_eq!(c.matrix.elements[12..15], [7.0, 8.0, 9.0]);
    assert_eq!(c.position, Vector3::new(0.0, 0.0, 0.0));
}

#[test]
fn lights_take_their_arguments_targets_and_shadows() {
    let object = ObjectLoader::new()
        .parse(&document(json!({
            "type": "Group",
            "children": [
                {
                    "type": "SpotLight", "color": 0x00ff00, "intensity": 3, "distance": 9,
                    "angle": 0.5, "penumbra": 0.25, "decay": 1, "target": "aim", "castShadow": true,
                    "shadow": {
                        "bias": -0.01, "mapSize": [1024, 256], "mapType": 1016,
                        "camera": { "type": "PerspectiveCamera", "near": 2, "far": 30 },
                    },
                },
                {
                    "type": "DirectionalLight", "target": "elsewhere",
                    "shadow": { "camera": {
                        "type": "OrthographicCamera", "left": -1, "right": 2, "top": 3, "bottom": -4,
                        "near": 1, "far": 10,
                    } },
                },
                { "type": "Object3D", "uuid": "aim", "position": [4, 5, 6] },
            ],
        })))
        .expect("the lights parse");
    let root = object.borrow();

    let mut spot = root.children[0].borrow_mut();
    let spot = spot.light_mut().expect("a light");
    assert_eq!(spot.light.color, Color::from_hex(0x00ff00));
    assert_eq!(
        (
            spot.light.intensity,
            spot.distance,
            spot.angle,
            spot.penumbra,
            spot.decay
        ),
        (3.0, 9.0, 0.5, 0.25, 1.0)
    );
    assert!(spot.cast_shadow);
    // The target is the node in the tree, though it comes later in the file.
    let target = spot.target.as_ref().expect("a target");
    assert_eq!(target.borrow().id, root.children[2].borrow().id);
    let shadow = spot.shadow.as_ref().expect("a shadow");
    assert_eq!(shadow.bias, -0.01);
    assert_eq!(shadow.map_size, Vector2::new(1024.0, 256.0));
    assert_eq!(shadow.map_type, TextureType::HalfFloat);
    assert_eq!((shadow.camera.near(), shadow.camera.far()), (2.0, 30.0));

    let mut sun = root.children[1].borrow_mut();
    let sun = sun.light_mut().expect("a light");
    let target = sun.target.as_ref().expect("the constructor's target");
    assert_eq!(target.borrow().position, Vector3::new(0.0, 0.0, 0.0));
    let ShadowCamera::Orthographic(camera) = &sun.shadow.as_ref().unwrap().camera else {
        panic!("an orthographic shadow camera");
    };
    assert_eq!(
        (camera.left, camera.right, camera.top, camera.bottom),
        (-1.0, 2.0, 3.0, -4.0)
    );
}

#[test]
fn materials_start_from_the_class_and_take_the_json() {
    // An empty JSON is the class's constructor.
    let standard = material(json!({ "type": "MeshStandardMaterial" })).unwrap();
    assert_eq!(standard.kind, MaterialKind::Standard);
    assert_eq!((standard.roughness, standard.metalness), (1.0, 0.0));
    let phong = material(json!({ "type": "MeshPhongMaterial" })).unwrap();
    assert_eq!(phong.specular, Color::from_hex(0x111111));

    let m = material(json!({
        "type": "MeshLambertMaterial",
        "side": 2, "blending": 2, "transparent": true, "opacity": 0.5,
        "polygonOffset": true, "polygonOffsetFactor": 1, "polygonOffsetUnits": -2,
        "depthFunc": 7, "vertexColors": 2, "normalScale": 3, "normalMapType": 1, "blendSrcAlpha": 201,
        "blendColor": 255, "blendAlpha": 0.25,
        "allowOverride": false,
        // three's defaults for what the port has no field for
        "toneMapped": true, "dithering": true, "envMapIntensity": 2,
    }))
    .unwrap();
    assert_eq!((m.side, m.blending), (Side::Double, Blending::Additive));
    assert_eq!((m.transparent, m.opacity), (true, 0.5));
    assert_eq!(m.depth_func, DepthFunc::NotEqual);
    assert!(m.polygon_offset);
    assert_eq!(
        (m.polygon_offset_factor, m.polygon_offset_units),
        (1.0, -2.0)
    );
    assert!(m.vertex_colors && !m.allow_override);
    assert_eq!(m.normal_scale, Vector2::new(3.0, 3.0));
    assert_eq!(
        m.normal_map_type,
        three_rs::materials::NormalMapType::ObjectSpace
    );
    assert_eq!(
        m.blend_src_alpha,
        Some(three_rs::materials::BlendFactor::One)
    );

    assert_eq!((m.blend_color, m.blend_alpha), (Color::from_hex(255), 0.25));
    let dashed = material(json!({
        "type": "LineDashedMaterial", "scale": 2, "dashSize": 0.5, "gapSize": 0.25,
    }))
    .unwrap();
    assert_eq!(dashed.kind, MaterialKind::LineDashed);
    assert_eq!(
        (dashed.scale, dashed.dash_size, dashed.gap_size),
        (2.0, 0.5, 0.25)
    );

    // A physical material's reflectivity is its ior.
    let physical = material(json!({
        "type": "MeshPhysicalMaterial", "reflectivity": 0.5, "attenuationDistance": null,
        "iridescenceThicknessRange": [10, 20],
    }))
    .unwrap();
    assert!((physical.ior - 1.5).abs() < 1e-12);
    assert_eq!(physical.attenuation_distance, f64::INFINITY);
    assert_eq!(
        (
            physical.iridescence_thickness_minimum,
            physical.iridescence_thickness_maximum
        ),
        (10.0, 20.0)
    );
}

#[test]
fn an_image_can_be_a_data_uri() {
    // One red pixel.
    let png = "data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR4\
               nGP4z8DwHwAFAAH/iZk9HQAAAABJRU5ErkJggg==";
    let mut json = document(json!({ "type": "Mesh", "geometry": "g", "material": "m" }));
    json["materials"][0]["map"] = "t".into();
    json["textures"] = json!([{
        "uuid": "t", "image": "i", "colorSpace": "srgb", "wrap": ["RepeatWrapping", 1002],
        "repeat": [2, 3], "minFilter": 1003, "magFilter": "NearestFilter", "flipY": false,
    }]);
    json["images"] = json!([{ "uuid": "i", "url": png }]);
    let object = ObjectLoader::new().parse(&json).expect("it parses");
    let object = object.borrow();
    let Payload::Mesh(mesh) = &object.payload else {
        panic!("a Mesh");
    };
    let map = mesh.material.as_ref().unwrap().map.clone().expect("a map");
    assert_eq!(map.size(), (1, 1));
    assert_eq!(map.color_space(), three_rs::ColorSpace::Srgb);
    assert_eq!(map.wrapping(), (Wrapping::Repeat, Wrapping::MirroredRepeat));
    let inner = map.borrow();
    assert_eq!(inner.data.as_deref(), Some(&[255, 0, 0, 255][..]));
    assert_eq!(inner.repeat, Vector2::new(2.0, 3.0));
    assert_eq!(inner.min_filter, MinFilter::Nearest);
    assert_eq!(inner.mag_filter, TextureFilter::Nearest);
    assert!(!inner.flip_y);
}

#[test]
fn a_physical_material_has_its_maps() {
    let png = "data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR4\
               nGP4z8DwHwAFAAH/iZk9HQAAAABJRU5ErkJggg==";
    let mut json = document(json!({ "type": "Mesh", "geometry": "g", "material": "m" }));
    json["materials"][0] = json!({
        "uuid": "m", "type": "MeshPhysicalMaterial", "sheenColorMap": "t",
        "sheenRoughnessMap": "t", "specularIntensityMap": "t", "diffuseRoughnessMap": "t",
    });
    json["textures"] = json!([{ "uuid": "t", "image": "i" }]);
    json["images"] = json!([{ "uuid": "i", "url": png }]);
    let object = ObjectLoader::new().parse(&json).expect("it parses");
    let object = object.borrow();
    let Payload::Mesh(mesh) = &object.payload else {
        panic!("a Mesh");
    };
    let material = mesh.material.as_ref().expect("one material");
    assert!(material.sheen_color_map.is_some());
    assert!(material.sheen_roughness_map.is_some());
    assert!(material.specular_intensity_map.is_some());
    assert!(material.diffuse_roughness_map.is_some());
}

/// What the port cannot draw the same is named, not dropped.
#[test]
fn what_is_not_ported_is_an_error() {
    for (object, what) in [
        (
            json!({ "type": "PerspectiveCamera" }),
            "ObjectLoader object type",
        ),
        (json!({ "type": "SkinnedMesh" }), "ObjectLoader object type"),
        (json!({ "type": "Scene" }), "ObjectLoader object type"),
        (
            json!({ "type": "Mesh", "geometry": "none", "material": "m" }),
            "ObjectLoader geometry uuid",
        ),
        (
            json!({ "type": "Mesh", "geometry": "g", "material": ["m", "none"] }),
            "ObjectLoader material uuid",
        ),
        (
            json!({ "type": "Group", "children": [{ "type": "LOD" }] }),
            "ObjectLoader object type",
        ),
    ] {
        assert_eq!(rejected(&document(object)), what);
    }

    for (key, value) in [
        ("envMap", json!("t")),
        ("toneMapped", json!(false)),
        ("clippingPlanes", json!([{}])),
    ] {
        let mut json = json!({ "type": "MeshBasicMaterial" });
        json[key] = value;
        assert!(
            matches!(material(json), Err(Error::UnsupportedFormat { what, .. }) if what == key),
            "{key}"
        );
    }

    let mut json = document(json!({ "type": "Group" }));
    json["animations"] = json!([{}]);
    assert_eq!(rejected(&json), "ObjectLoader section");

    let mut json = document(json!({ "type": "Group" }));
    json["images"] = json!([{ "uuid": "i", "url": ["a", "b", "c", "d", "e", "f"] }]);
    assert!(rejected(&json).starts_with("ObjectLoader image"));
}
