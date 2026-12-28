//! What is left of `LightProbe` since three.js r188 stopped evaluating it: a
//! probe in a scene adds nothing to a material's shader, and the class, its
//! generator and its helper are inert. Also `getShIrradianceAt()`, which r188
//! keeps for `LightProbeGrid`, pinned against three.js' own WGSL. No GPU is
//! needed.

#![allow(deprecated)] // the deprecated classes are the subject

use three_rs::addons::helpers::LightProbeHelper;
use three_rs::addons::lights::LightProbeGenerator;
use three_rs::lights::LightKind;
use three_rs::materials::phong::LightDesc;
use three_rs::materials::{setup, MeshBasicNodeMaterial, SetupContext};
use three_rs::math::{Color, SphericalHarmonics3, Vector3};
use three_rs::nodes::tsl::{
    float, get_sh_irradiance_at, normal_world, uniform_array_vec3, vec4_join,
};
use three_rs::nodes::NodeBuilder;
use three_rs::textures::Image;
use three_rs::{CubeTexture, LightProbe};

fn fragment(material: &MeshBasicNodeMaterial, kinds: &[LightKind]) -> String {
    let ctx = SetupContext {
        lights: kinds
            .iter()
            .enumerate()
            .map(|(index, &kind)| LightDesc {
                color_node: None,
                index,
                projection: None,
                kind,
                ies_map: None,
                shadow_map: None,
                probe_grid: None,
            })
            .collect(),
        ..SetupContext::default()
    };
    let flow = setup(material, &ctx, None);
    NodeBuilder::new()
        .with_output_components(4)
        .build(&flow)
        .fragment_wgsl
}

/// Replaces every `nodeUniform<digits>` with `nodeUniformN`: the digits count
/// the program's uniforms, which differ between three's page and this one.
fn normalise(wgsl: &str) -> String {
    let mut out = String::with_capacity(wgsl.len());
    let mut rest = wgsl;
    while let Some(at) = rest.find("nodeUniform") {
        let (head, tail) = rest.split_at(at + "nodeUniform".len());
        out.push_str(head);
        let digits = tail.len() - tail.trim_start_matches(|c: char| c.is_ascii_digit()).len();
        out.push('N');
        rest = &tail[digits..];
    }
    out.push_str(rest);
    out
}

fn lines(wgsl: &str) -> Vec<String> {
    normalise(wgsl)
        .lines()
        .map(|l| l.trim().to_owned())
        .collect()
}

/// `getShIrradianceAt()` as three emits it, copied from a dump of
/// `webgpu_lightprobe` (a page r188 deleted; the function has not changed
/// since) with the buffer under its r188 name.
const THREE_SH: &str = "( ( ( ( ( ( ( ( ( nodeUniformN.value[ 0u ].xyz * vec3<f32>( 0.886227 ) ) + ( ( nodeUniformN.value[ 1u ].xyz * vec3<f32>( 1.023328 ) ) * vec3<f32>( normalWorld.y ) ) ) + ( ( nodeUniformN.value[ 2u ].xyz * vec3<f32>( 1.023328 ) ) * vec3<f32>( normalWorld.z ) ) ) + ( ( nodeUniformN.value[ 3u ].xyz * vec3<f32>( 1.023328 ) ) * vec3<f32>( normalWorld.x ) ) ) + ( ( ( nodeUniformN.value[ 4u ].xyz * vec3<f32>( 0.858086 ) ) * vec3<f32>( normalWorld.x ) ) * vec3<f32>( normalWorld.y ) ) ) + ( ( ( nodeUniformN.value[ 5u ].xyz * vec3<f32>( 0.858086 ) ) * vec3<f32>( normalWorld.y ) ) * vec3<f32>( normalWorld.z ) ) ) + ( nodeUniformN.value[ 6u ].xyz * vec3<f32>( ( ( ( normalWorld.z * normalWorld.z ) * 0.743125 ) - 0.247708 ) ) ) ) + ( ( ( nodeUniformN.value[ 7u ].xyz * vec3<f32>( 0.858086 ) ) * vec3<f32>( normalWorld.x ) ) * vec3<f32>( normalWorld.z ) ) ) + ( ( nodeUniformN.value[ 8u ].xyz * vec3<f32>( 0.429043 ) ) * vec3<f32>( ( ( normalWorld.x * normalWorld.x ) - ( normalWorld.y * normalWorld.y ) ) ) ) )";

const ZERO: &str = "irradiance = vec3<f32>( 0.0, 0.0, 0.0 );";

fn position(lines: &[String], wanted: &str) -> usize {
    lines
        .iter()
        .position(|l| l == wanted)
        .unwrap_or_else(|| panic!("no line `{wanted}` in\n{}", lines.join("\n")))
}

/// The irradiance lines after the last zero must hold every add, so no add
/// is wiped by a later zero.
fn assert_no_zero_after(lines: &[String], add: usize) {
    let late_zero = lines[add..].iter().any(|l| l == ZERO);
    assert!(
        !late_zero,
        "irradiance zeroed after an add:\n{}",
        lines.join("\n")
    );
}

#[test]
fn sh_irradiance_is_three_js_verbatim() {
    let coefficients = uniform_array_vec3(&[[0.0; 3]; 9]);
    let mut m = MeshBasicNodeMaterial::new();
    m.fragment_node = Some(vec4_join(vec![
        get_sh_irradiance_at(normal_world(), &coefficients),
        float(1.0),
    ]));
    let wgsl = normalise(&fragment(&m, &[]));
    assert!(wgsl.contains(THREE_SH), "no `{THREE_SH}` in\n{wgsl}");
}

/// `LightsNode.setupLightsNode()` finds no node registered for a `LightProbe`
/// and skips it, so the shader is the one without the probe.
#[test]
fn a_probe_adds_nothing() {
    let white = Color::from_hex(0xffffff);
    for m in [
        MeshBasicNodeMaterial::standard(white, 0.0, 0.0),
        MeshBasicNodeMaterial::phong(white),
        MeshBasicNodeMaterial::lambert(white),
    ] {
        let without = fragment(&m, &[LightKind::Directional]);
        let with = fragment(&m, &[LightKind::Directional, LightKind::Probe]);
        assert_eq!(normalise(&with), normalise(&without));
    }
}

/// `LightProbeGenerator` returns `new LightProbe()` whatever it is given, and
/// `LightProbeHelper` is an invisible mesh that keeps its two fields.
#[test]
fn generator_and_helper_are_inert() {
    let cube = CubeTexture::new((0..6).map(|_| Image::rgba8(1, 1, vec![255; 4])).collect());
    let probe = LightProbeGenerator::from_cube_texture(&cube).unwrap();
    {
        let object = probe.borrow();
        let light = object.light().unwrap();
        assert_eq!(light.kind, LightKind::Probe);
        assert_eq!(light.light.intensity, 1.0);
        for c in light.sh.coefficients {
            assert_eq!((c.x, c.y, c.z), (0.0, 0.0, 0.0));
        }
    }

    let helper = LightProbeHelper::new(&probe, 2.0);
    assert_eq!(helper.node.borrow().object_type, "LightProbeHelper");
    assert!(!helper.node.borrow().visible);
    assert_eq!(helper.size, 2.0);
}

/// The class keeps its data half: `sh`, and `copy()`.
#[test]
fn a_probe_keeps_its_coefficients() {
    let mut sh = SphericalHarmonics3::default();
    sh.coefficients[3] = Vector3::new(1.0, 2.0, 3.0);
    let source = LightProbe::new(sh, 0.5);
    let target = LightProbe::new(SphericalHarmonics3::default(), 1.0);
    LightProbe::copy(&target, &source);
    let object = target.borrow();
    let light = object.light().unwrap();
    assert_eq!(light.light.intensity, 0.5);
    let c = light.sh.coefficients[3];
    assert_eq!((c.x, c.y, c.z), (1.0, 2.0, 3.0));
}

/// Regression: Phong with a hemisphere light and no ambient light used to
/// zero `irradiance` after the hemisphere's add, so the light did nothing.
#[test]
fn phong_hemisphere_without_ambient_keeps_its_irradiance() {
    let m = MeshBasicNodeMaterial::phong(Color::from_hex(0xffffff));
    let l = lines(&fragment(&m, &[LightKind::Hemisphere]));
    let add = l
        .iter()
        .position(|l| l.starts_with("irradiance = ( irradiance + mix("))
        .expect("hemisphere add");
    assert!(position(&l, ZERO) < add);
    assert_no_zero_after(&l, add);
}
