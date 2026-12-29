//! three.js 5f610f5 test/unit/src/materials/Material.tests.js.
//! Fixture from new Material().toJSON() before and after the assignments below,
//! excluding only the randomly generated UUID.
use std::cell::Cell;
use std::rc::Rc;

use serde_json::{json, Value};
use three_rs::core::{EventDispatcher, EventListener};
use three_rs::loaders::MaterialLoader;
use three_rs::materials::{
    BlendEquation, BlendFactor, Blending, DepthFunc, MeshBasicNodeMaterial as Material, Side,
    StencilFunc, StencilOp,
};
use three_rs::math::Color;

#[test]
fn instancing_type_and_is_material() {
    // Rust's concrete type supplies the isMaterial check.
    let m: Material = Material::new();
    assert_eq!(m.to_material_json()["type"], "Material");
    assert!(!m.dithering);
    m.dispose();
}

#[test]
fn extending_and_dispose() {
    let m = Material::new();
    let dispatcher: &EventDispatcher = m.object.events();
    let disposed = Rc::new(Cell::new(false));
    let flag = disposed.clone();
    dispatcher.add_event_listener(
        "dispose",
        &EventListener::new(move |name, _, _| {
            assert_eq!(name, "dispose");
            flag.set(true);
        }),
    );
    m.clone().dispose();
    assert!(!disposed.get());
    m.dispose();
    assert!(disposed.get());
}

fn assert_export(m: &Material, case: &str) {
    let reference: Value = serde_json::from_str(include_str!("fixtures/material.json")).unwrap();
    let mut actual = m.to_material_json();
    assert_eq!(
        actual.as_object_mut().unwrap().remove("uuid").unwrap(),
        m.object.uuid()
    );
    // JS has a single number type. Normalize JSON integers and floats for comparison.
    let expected = &reference[case];
    assert_eq!(
        actual.as_object().unwrap().len(),
        expected.as_object().unwrap().len()
    );
    for (key, value) in expected.as_object().unwrap() {
        let field = actual.get(key).unwrap_or_else(|| panic!("missing {key}"));
        if value.is_number() {
            assert_eq!(field.as_f64(), value.as_f64(), "{key}");
        } else {
            assert_eq!(field, value, "{key}");
        }
    }
}

#[test]
fn base_material_json_matches_r187() {
    let mut m = Material::new();
    assert_export(&m, "defaults");
    let uuid = m.object.uuid().to_owned();
    m.name = "paint".into();
    m.blending = Blending::Custom;
    m.side = Side::Double;
    m.shadow_side = Some(Side::Back);
    m.vertex_colors = true;
    m.opacity = 0.25;
    m.transparent = true;
    m.blend_src = BlendFactor::DstAlpha;
    m.blend_dst = BlendFactor::DstColor;
    m.blend_equation = BlendEquation::ReverseSubtract;
    m.blend_src_alpha = Some(BlendFactor::One);
    m.blend_dst_alpha = Some(BlendFactor::Zero);
    m.blend_equation_alpha = Some(BlendEquation::Max);
    m.blend_color = Color::from_hex(0x123456);
    m.blend_alpha = 0.5;
    m.depth_func = DepthFunc::Greater;
    m.depth_test = false;
    m.depth_write = false;
    m.color_write = false;
    m.clip_intersection = true;
    m.clip_shadows = true;
    m.stencil_write_mask = 19;
    m.stencil_func = StencilFunc::NotEqual;
    m.stencil_ref = 11;
    m.stencil_func_mask = 23;
    m.stencil_fail = StencilOp::Invert;
    m.stencil_z_fail = StencilOp::IncrementWrap;
    m.stencil_z_pass = StencilOp::Replace;
    m.stencil_write = true;
    m.polygon_offset = true;
    m.polygon_offset_factor = -1.5;
    m.polygon_offset_units = 2.0;
    m.dithering = true;
    m.alpha_test = 0.125;
    m.alpha_hash = true;
    m.alpha_to_coverage = true;
    m.premultiplied_alpha = true;
    m.force_single_pass = true;
    m.allow_override = false;
    m.visible = false;
    m.tone_mapped = false;
    m.user_data = Rc::new(json!({"finish":"matte"}));
    assert_export(&m, "customized");
    assert_eq!(m.object.uuid(), uuid);
    let mut copy = m.clone();
    assert_ne!(copy.object.uuid(), uuid);
    assert_export(&copy, "customized");
    Rc::make_mut(&mut copy.user_data)["finish"] = json!("gloss");
    assert_eq!(m.user_data["finish"], "matte");
}

#[test]
fn loader_keeps_dithering_and_serialized_identity() {
    let loader = MaterialLoader::new();
    let mut input = json!({"type":"MeshBasicMaterial", "uuid":"source", "dithering":true,
                           "userData":["matte"], "allowOverride":false, "toneMapped":false,
                           "clipIntersection":true, "clipShadows":true, "blendColor":0x123456,
                           "blendAlpha":0.5});
    let m = loader.parse(&input).unwrap().material;
    assert!(m.dithering);
    let data = m.to_material_json();
    for key in input.as_object().unwrap().keys().filter(|k| *k != "type") {
        assert_eq!(data[key], input[key]);
    }
    input["dithering"] = json!(1);
    assert!(loader.parse(&input).is_err());
}
