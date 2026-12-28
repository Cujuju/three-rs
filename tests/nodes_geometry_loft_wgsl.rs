//! The WGSL gate for `webgpu_geometry_loft`: all 17 of the page's materials
//! against three's own dump of it at r188 (`tests/fixtures/webgpu_geometry_loft`,
//! `tools/dump-webgpu.mjs`).

use three_rs::lights::LightKind;
use three_rs::materials::environment::Environment;
use three_rs::materials::phong::{LightDesc, ShadowMap};
use three_rs::materials::{setup, SetupContext};
use three_rs::nodes::pmrem_node::PmremEnvironment;
use three_rs::nodes::NodeBuilder;
use three_rs::{DepthTexture, Texture};

#[path = "wgsl/canonical.rs"]
mod canonical;
#[path = "wgsl/fold.rs"]
mod fold;
#[allow(dead_code)]
#[path = "../examples/webgpu_geometry_loft.rs"]
mod page;

use canonical::{assert_same, flow};
use fold::fold_lit;

/// [`fold_lit`], with three more of a shadowed light's differences put aside:
/// the `NORMAL_` prefix, which the port also gives `normalViewGeometry`; the
/// name three gives one of the temps; and the uniforms' numbers, given again
/// in the order they are read, since the port asks for the light's colour
/// ahead of the shadow's intensity.
fn normal(wgsl: &str) -> String {
    let text = fold_lit(
        &wgsl
            .replace("NORMAL_normalViewGeometry", "normalViewGeometry")
            .replace("multiScatteringCompensation", "nodeConst999"),
    );
    let mut seen: Vec<&str> = Vec::new();
    let mut out = String::new();
    let mut rest = text.as_str();
    while let Some(at) = rest.find(".u") {
        let digits = rest[at + 2..]
            .find(|c: char| !c.is_ascii_digit())
            .unwrap_or(rest.len() - at - 2);
        let (head, tail) = rest.split_at(at + 2 + digits);
        out.push_str(&head[..at + 2]);
        if digits > 0 {
            let name = &head[at + 2..];
            let index = seen.iter().position(|seen| *seen == name);
            out.push_str(&index.unwrap_or(seen.len()).to_string());
            if index.is_none() {
                seen.push(name);
            }
        }
        rest = tail;
    }
    out + rest
}

#[test]
fn every_material_matches_three() {
    let environment = PmremEnvironment::from_equirectangular(&Texture::new(2, 1, Some(vec![0; 8])));
    let context = SetupContext {
        environment: Some(Environment::Pmrem(environment.handle())),
        lights: vec![LightDesc {
            index: 0,
            kind: LightKind::Directional,
            shadow_map: Some(ShadowMap::Planar(DepthTexture::new())),
            projection: None,
            probe_grid: None,
            ies_map: None,
            color_node: None,
        }],
        ..SetupContext::default()
    };

    let page = page::exhibition();
    let lofts = &page.lofts;
    for (name, mesh) in [
        ("floor", &page.floor),
        ("curtain", &lofts[0]),
        ("pedestal", &lofts[1]),
        ("porcelain", &lofts[2]),
        ("liquid", &page.liquid),
        ("vase", &lofts[6]),
        ("shell", &lofts[8]),
        ("star", &lofts[10]),
        ("ribbon", &lofts[12]),
        ("tube", &lofts[14]),
        ("pumpkin", &lofts[16]),
        ("pumpkin_stem", &lofts[17]),
        ("mushroom_cap", &lofts[19]),
        ("mushroom_stem", &lofts[20]),
        ("goblet", &lofts[22]),
        ("stanchion", &lofts[23]),
        ("rope", &lofts[24]),
    ] {
        let mesh = mesh.borrow();
        let material = mesh.mesh().unwrap().material.as_ref().unwrap();
        let program = NodeBuilder::new().build(&setup(material, &context, None));
        let fixture = |stage: &str| {
            std::fs::read_to_string(format!(
                "{}/tests/fixtures/webgpu_geometry_loft/{name}.{stage}.wgsl",
                env!("CARGO_MANIFEST_DIR")
            ))
        };
        // Three's modules are shared, and so is a fixture: four of the
        // materials draw with the vertex stage of another.
        match fixture("vertex") {
            Ok(three) => assert_same(flow(&program.vertex_wgsl), flow(&three), name),
            Err(_) => assert!(
                ["floor", "tube", "pumpkin_stem", "goblet"].contains(&name),
                "{name} has no vertex fixture"
            ),
        }
        let three = fixture("fragment").unwrap();
        assert_same(&normal(&program.fragment_wgsl), &normal(&three), name);
    }
}
