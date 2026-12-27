//! `CSMShadowNode`'s two graphs. The standard one is pinned against three.js
//! r188's own WGSL for `webgpu_shadowmap_csm` (`m03_fragment_fragment.wgsl` of
//! `tools/dump-webgpu.mjs`); its lines are copied from the dump, with three's
//! names for uniforms and temporaries replaced by patterns. No page reaches
//! `_setupFade()` (the example's GUI entry is commented out), so that graph is
//! checked against the JavaScript.
//!
//! No GPU is needed.

use three_rs::addons::csm::{CsmParameters, CsmShadowNode};
use three_rs::lights::LightKind;
use three_rs::materials::phong::{LightDesc, ShadowBaseNodeRef, ShadowMap};
use three_rs::materials::{setup, MeshBasicNodeMaterial, SetupContext};
use three_rs::nodes::NodeBuilder;
use three_rs::textures::DepthTexture;
use three_rs::{Color, DirectionalLight};

/// The body of the page's Phong shader: a plain directional light, then the
/// cascaded one, whose four lights follow the light list.
fn fragment(fade: bool) -> String {
    let light = DirectionalLight::new(Color::from_hex(0xffffff), 3.0);
    let csm = CsmShadowNode::new(
        &light,
        CsmParameters {
            cascades: 4,
            ..CsmParameters::default()
        },
    );
    csm.fade.set(fade);
    let light = |index, shadow_map| LightDesc {
        probe_grid: None,
        projection: None,
        ies_map: None,
        color_node: None,
        index,
        kind: LightKind::Directional,
        shadow_map,
    };
    let ctx = SetupContext {
        lights: vec![
            light(1, None),
            light(
                2,
                Some(ShadowMap::Base {
                    node: ShadowBaseNodeRef(csm),
                    shadows: (3..7)
                        .map(|i| (i, ShadowMap::Planar(DepthTexture::new())))
                        .collect(),
                }),
            ),
        ],
        ..SetupContext::default()
    };
    let material = MeshBasicNodeMaterial::phong(Color::from_hex(0x252a34));
    NodeBuilder::new()
        .with_output_components(4)
        .build(&setup(&material, &ctx, None))
        .fragment_wgsl
}

/// `nodeUniform12` → `nodeUniform#`, and the same for `nodeVar`.
fn unnumbered(wgsl: &str) -> String {
    let mut out = String::new();
    let mut rest = wgsl;
    while let Some(at) = ["nodeUniform", "nodeVar"]
        .iter()
        .filter_map(|name| rest.find(name).map(|i| i + name.len()))
        .min()
    {
        out.push_str(&rest[..at]);
        rest = &rest[at..];
        let digits = rest.len() - rest.trim_start_matches(|c: char| c.is_ascii_digit()).len();
        if digits > 0 {
            out.push('#');
            rest = &rest[digits..];
        }
    }
    out + rest
}

/// Asserts `lines` appear in `wgsl` in order, other lines between them.
fn assert_in_order(wgsl: &str, lines: &[&str]) {
    let mut have = wgsl.lines().map(str::trim);
    for line in lines {
        assert!(
            have.any(|l| l == *line),
            "missing or out of order: {line}\n{wgsl}"
        );
    }
}

#[test]
fn the_standard_graph_matches_three() {
    let wgsl = unnumbered(&fragment(false));
    assert!(wgsl.contains(
        "struct cascadesStruct {\n\tvalue : array< vec4<f32>, 4 >\n};\n\
         @binding( 1 ) @group( 0 )\nvar<uniform> cascades : cascadesStruct;"
    ));
    let mut lines = vec![
        "shadowFar : f32,",
        "shadowPositionWorld = v_positionWorld;",
        "shadowValue = vec4<f32>( 1.0, 1.0, 1.0, 1.0 );",
        "cascade = vec2<f32>( 0.0, 0.0 );",
        "cascade = cascades.value[ 0u ].xy;",
        "linearDepth = ( ( v_positionView.z + render.nodeUniform# ) / ( render.nodeUniform# - render.shadowFar ) );",
    ];
    let cascade = [
        "if ( ( ( linearDepth >= cascade.x ) && ( linearDepth <= cascade.y ) ) ) {",
        "shadowPositionWorld = v_positionWorld;",
        "normalWorld = normalize( ( vec4<f32>( normalView, 0.0 ) * render.cameraViewMatrix ).xyz );",
        "nodeVar# = 1.0;",
    ];
    lines.extend(cascade);
    for i in [
        "cascade = cascades.value[ 1u ].xy;",
        "cascade = cascades.value[ 2u ].xy;",
        "cascade = cascades.value[ 3u ].xy;",
    ] {
        lines.push(i);
        lines.extend(cascade);
    }
    assert_in_order(&wgsl, &lines);

    // Assigned once, ahead of the branches: inside one it would undo the
    // cascade before it.
    assert_eq!(
        wgsl.matches("shadowValue = vec4<f32>( 1.0, 1.0, 1.0, 1.0 );")
            .count(),
        1
    );
    assert_eq!(wgsl.matches("shadowValue = ").count(), 5);
    assert_eq!(
        wgsl.matches("= textureSampleCompare(").count(),
        4 * 5,
        "five taps of each cascade's map"
    );
}

#[test]
fn the_fade_graph_blends_neighbouring_cascades() {
    let wgsl = unnumbered(&fragment(true));
    assert_in_order(
        &wgsl,
        &[
            "shadowValue = vec4<f32>( 1.0, 1.0, 1.0, 1.0 );",
            "cascade = vec2<f32>( 0.0, 0.0 );",
            "cascadeCenter = 0.0;",
            "margin = 0.0;",
            "csmX = 0.0;",
            "csmY = 0.0;",
            // the first cascade: no fade towards the camera
            "cascade = cascades.value[ 0u ].xy;",
            "cascadeCenter = ( ( cascade.x + cascade.y ) / 2.0 );",
            "margin = ( 0.25 * pow( nodeVar#, 2.0 ) );",
            "csmX = ( cascade.x - ( margin / 2.0 ) );",
            "csmY = ( cascade.y + ( margin / 2.0 ) );",
            "if ( ( ( linearDepth >= csmX ) && ( linearDepth <= csmY ) ) ) {",
            "nodeVar# = min( ( linearDepth - csmX ), ( csmY - linearDepth ) );",
            "if ( ( linearDepth > cascadeCenter ) ) {",
            "nodeVar# = clamp( ( nodeVar# / margin ), 0.0, 1.0 );",
            // the last: it ends where the shadow does
            "cascade = cascades.value[ 3u ].xy;",
            "csmX = ( cascade.x - ( margin / 2.0 ) );",
            "csmY = cascade.y;",
        ],
    );
    assert_eq!(
        wgsl.matches("csmY = ( cascade.y + ( margin / 2.0 ) );")
            .count(),
        3
    );
    assert_eq!(
        wgsl.matches("if ( ( linearDepth > cascadeCenter ) ) {")
            .count(),
        1
    );
    assert_eq!(wgsl.matches("shadowValue = ( shadowValue - ").count(), 4);
}
