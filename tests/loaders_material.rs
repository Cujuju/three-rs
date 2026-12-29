//! MaterialLoader at three.js 5f610f5. See tools/material_loader_reference.mjs.
use std::cell::RefCell;
use std::rc::Rc;

use serde_json::{json, Value};
use three_rs::loaders::{Loader, LoadingManager, MaterialLoader};
use three_rs::materials::{BlendFactor, DepthFunc, MaterialKind, Side, StencilOp};
use three_rs::math::{ColorSpace, EulerOrder, Vector2};
use three_rs::nodes::TextureSource;
use three_rs::textures::{CubeTexture, Texture};
use three_rs::Error;

// JSON decimal decoding and the physical reflectivity setter can round by an ulp.
const JSON_TOLERANCE: f64 = 2.0 * f64::EPSILON;

fn reference() -> Value {
    serde_json::from_str(include_str!("fixtures/loaders/material.json")).unwrap()
}

#[test]
fn sparse_defaults_and_full_material_exports() {
    let loader = MaterialLoader::new();
    let data = reference();
    for row in data["defaults"].as_array().unwrap() {
        let mut full = data["common"].clone();
        full.as_object_mut()
            .unwrap()
            .extend(row.as_object().unwrap().clone());
        let loaded = loader.parse(&full).unwrap();
        assert_eq!(loaded.uuid.as_deref(), row["uuid"].as_str());
        assert_eq!(loaded.material_type, row["type"]);
        let sparse = loader.parse(&json!({"type":row["type"]})).unwrap();
        assert_ne!(sparse.material.id.get(), loaded.material.id.get());
        for m in [sparse.material, loaded.material] {
            assert_eq!(m.transparent, row["transparent"]);
            if let Some(hex) = row["color"].as_u64() {
                assert_eq!(u64::from(m.color.get_hex(ColorSpace::Srgb)), hex);
            }
            assert_eq!(m.opacity, 1.0);
            assert!(m.depth_write && m.depth_test);
            if m.kind == MaterialKind::Physical {
                assert!((m.ior - 1.5).abs() <= JSON_TOLERANCE);
                assert_eq!(m.reflectivity, 0.5);
                assert!(m.attenuation_distance.is_infinite());
            }
        }
    }
}

#[test]
fn standard_and_physical_share_handles_and_match_from_json() {
    let data = reference();
    let shared = Texture::new(1, 1, None);
    let sky = CubeTexture::new(vec![]);
    let loader = MaterialLoader::new().set_textures(
        [
            ("shared".into(), TextureSource::Texture2D(shared.clone())),
            ("sky".into(), TextureSource::Cube(sky.clone())),
        ]
        .into(),
    );
    for (name, kind) in [
        ("standard", MaterialKind::Standard),
        ("physical", MaterialKind::Physical),
    ] {
        let row = &data[name];
        let mut input = row["input"].clone();
        input["envMap"] = json!("shared");
        let parsed = loader.parse(&input).unwrap().material;
        assert_eq!(parsed.equirect_env_map.unwrap().id(), shared.id());
        let m = loader.parse(&row["input"]).unwrap().material;
        assert_eq!(m.kind, kind);
        assert_eq!(
            m.map.as_ref().unwrap().id() == shared.id()
                && m.normal_map.as_ref().unwrap().id() == shared.id(),
            row["shared"]
        );
        assert_eq!(
            m.env_map.as_ref().unwrap().id() == sky.id(),
            row["environment"]
        );
        assert_eq!(m.alpha_map.is_none(), row["missing"]);
        assert_eq!(m.vertex_colors, row["vertexColors"]);
        assert_eq!(m.roughness, row["roughness"].as_f64().unwrap());
        assert_eq!(m.metalness, row["metalness"].as_f64().unwrap());
        for (i, value) in [m.color.r, m.color.g, m.color.b].into_iter().enumerate() {
            assert!((value - row["color"][i].as_f64().unwrap()).abs() <= JSON_TOLERANCE);
        }
        assert_eq!(m.normal_scale.x, row["normalScale"][0].as_f64().unwrap());
        assert_eq!(m.normal_scale.y, row["normalScale"][1].as_f64().unwrap());
        if kind == MaterialKind::Physical {
            assert!((m.ior - row["ior"].as_f64().unwrap()).abs() <= JSON_TOLERANCE);
            assert_eq!(m.clearcoat, row["clearcoat"].as_f64().unwrap());
            assert_eq!(m.transmission, row["transmission"].as_f64().unwrap());
            assert_eq!(m.clearcoat_normal_map.unwrap().id(), shared.id());
            assert_eq!(m.clearcoat_normal_scale, Vector2::new(0.5, -0.5));
            assert_eq!(m.iridescence_ior, 1.4);
            assert_eq!(m.iridescence_thickness_range, [90.0, 430.0]);
            assert_eq!(m.env_map_rotation.order, EulerOrder::YZX);
            assert_eq!(m.attenuation_distance, 5.0);
        }
    }
}

#[test]
fn material_identity_and_render_state() {
    let loaded = MaterialLoader::new()
        .parse(&json!({
            "type":"MeshPhongMaterial","name":"paint","uuid":"id","userData":{"tags":[1]},
            "side":2,"shadowSide":1,"depthFunc":6,"blendSrc":206,"blendDstAlpha":208,
            "stencilZPass":34055,"shininess":0,"depthWrite":false
        }))
        .unwrap();
    assert_eq!(loaded.user_data, json!({"tags":[1]}));
    let m = loaded.material;
    assert_eq!(m.name, "paint");
    assert_eq!(m.side, Side::Double);
    assert_eq!(m.shadow_side, Some(Side::Back));
    assert_eq!(m.depth_func, DepthFunc::Greater);
    assert_eq!(m.blend_src, BlendFactor::DstAlpha);
    assert_eq!(m.blend_dst_alpha, Some(BlendFactor::DstColor));
    assert_eq!(m.stencil_z_pass, StencilOp::IncrementWrap);
    assert_eq!(m.shininess, 0.0);
    assert!(!m.depth_write);
}

#[test]
fn unsupported_and_malformed_input_is_loud() {
    let loader = MaterialLoader::new()
        .set_textures([("cube".into(), TextureSource::Cube(CubeTexture::new(vec![])))].into());
    for input in reference()["errors"].as_array().unwrap() {
        assert!(matches!(loader.parse(input), Err(Error::Material { .. })));
    }
    for input in [
        json!({}),
        json!({"type":"ShaderMaterial"}),
        json!({"type":"Unknown"}),
    ] {
        assert!(matches!(loader.parse(&input), Err(Error::Material { .. })));
    }
    for (key, value) in [
        ("normalScale", json!([1])),
        ("map", json!("cube")),
        ("side", json!(3)),
        ("toneMapped", json!("false")),
        ("iridescenceMap", json!("missing")),
        ("custom", json!(1)),
        ("roughness", json!("1")),
    ] {
        let error = loader
            .parse(&json!({"type":"MeshPhysicalMaterial",key:value}))
            .unwrap_err();
        assert!(error.to_string().contains(key), "{error}");
    }
}

#[test]
fn load_reports_parse_failures_on_the_given_url_and_finishes() {
    let manager = LoadingManager::new();
    let log = Rc::new(RefCell::new(Vec::new()));
    let errors = log.clone();
    manager.set_on_error(move |url| errors.borrow_mut().push(url.to_owned()));
    let finishes = log.clone();
    manager.set_on_load(move || finishes.borrow_mut().push("done".into()));
    let dir = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("material");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("bad.json"), "{").unwrap();
    std::fs::write(dir.join("unsupported.json"), "{}").unwrap();
    std::fs::write(dir.join("valid.json"), r#"{"type":"SpriteMaterial"}"#).unwrap();
    let loader = MaterialLoader::new().with_manager(manager).set_path(dir);
    assert!(matches!(loader.load("bad.json"), Err(Error::Json { .. })));
    assert!(matches!(
        loader.load("unsupported.json"),
        Err(Error::Material { .. })
    ));
    assert_eq!(
        loader.load("valid.json").unwrap().material.kind,
        MaterialKind::Sprite
    );
    assert_eq!(
        *log.borrow(),
        ["bad.json", "done", "unsupported.json", "done", "done"]
    );
}
