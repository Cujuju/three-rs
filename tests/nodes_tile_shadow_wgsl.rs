//! `TileShadowNode`'s graph against three.js r188's own WGSL for
//! `webgpu_shadowmap_array` (`m09_fragment_fragment.wgsl` of
//! `tools/dump-webgpu.mjs`). The lines are copied from the dump, with three's
//! names for uniforms and temporaries replaced by patterns.
//!
//! No GPU is needed.

use three_rs::addons::shadows::{TileShadowNode, TileShadowParameters};
use three_rs::lights::{LightKind, ShadowFilter};
use three_rs::materials::phong::{LightDesc, ShadowBaseNodeRef, ShadowMap};
use three_rs::materials::{setup, MeshBasicNodeMaterial, SetupContext};
use three_rs::nodes::NodeBuilder;
use three_rs::{Color, DirectionalLight};

fn fragment(filter: ShadowFilter) -> String {
    let light = DirectionalLight::new(Color::from_hex(0xffffff), 3.0);
    let tiles = TileShadowNode::new(&light, TileShadowParameters::default());
    let map = tiles.depth_texture().clone();
    let ctx = SetupContext {
        lights: vec![LightDesc {
            probe_grid: None,
            projection: None,
            ies_map: None,
            color_node: None,
            index: 1,
            kind: LightKind::Directional,
            shadow_map: Some(ShadowMap::Base {
                node: ShadowBaseNodeRef(tiles),
                shadows: (0..4)
                    .map(|layer| {
                        let map = map.clone();
                        let filter = filter.clone();
                        (2 + layer as usize, ShadowMap::Layer { map, filter, layer })
                    })
                    .collect(),
            }),
        }],
        ..SetupContext::default()
    };
    let material = MeshBasicNodeMaterial::phong(Color::from_hex(0xdddddd));
    NodeBuilder::new()
        .with_output_components(4)
        .build(&setup(&material, &ctx, None))
        .fragment_wgsl
}

/// `nodeUniform12` → `nodeUniform#`, and the same for `nodeVar`. Three's
/// `nodeConst3`, a `let`, is a `nodeVar` in the port.
fn unnumbered(wgsl: &str) -> String {
    let mut out = String::new();
    let mut rest = wgsl;
    while let Some(at) = ["nodeUniform", "nodeVar", "nodeConst"]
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

/// The lines of `wgsl` from the shadow matrix to `shadowValue`.
fn shadow_lines(wgsl: &str) -> Vec<&str> {
    let lines = wgsl.lines().map(str::trim).filter(|l| !l.is_empty());
    let mut lines = lines.skip_while(|l| !l.contains("vec4<f32>( ( shadowPositionWorld"));
    let mut shadow = Vec::new();
    for line in &mut lines {
        shadow.push(line);
        if line.starts_with("shadowValue = ") {
            break;
        }
    }
    shadow
}

/// The dump's lines 105 to 123.
const THREE: &str = "\
let nodeConst1 = ( render.nodeUniform14 * vec4<f32>( ( shadowPositionWorld + ( normalWorld * vec3<f32>( render.nodeUniform15 ) ) ), 1.0 ) );
let nodeConst2 = ( nodeConst1.xyz / vec3<f32>( nodeConst1.w ) );
let nodeConst3 = vec3<f32>( nodeConst2.x, ( 1.0 - nodeConst2.y ), ( nodeConst2.z + render.nodeUniform16 ) );
let nodeConst4 = ( nodeConst3.xy * vec2<f32>( 2.0, 2.0 ) );
let nodeConst5 = clamp( floor( nodeConst4 ), vec2<f32>( 0.0, 0.0 ), vec2<f32>( 1.0, 1.0 ) );
let nodeConst6 = vec3<f32>( ( nodeConst4 - nodeConst5 ), nodeConst3.z );
if ( ( ( ( ( ( nodeConst6.x >= 0.0 ) && ( nodeConst6.x <= 1.0 ) ) && ( nodeConst6.y >= 0.0 ) ) && ( nodeConst6.y <= 1.0 ) ) && ( nodeConst6.z <= 1.0 ) ) ) {
nodeVar1 = textureSampleCompare( nodeUniform17, nodeUniform17_sampler, nodeConst6.xy, i32( ( ( nodeConst5.y * 2.0 ) + nodeConst5.x ) ), nodeConst6.z );
nodeVar0 = nodeVar1;
} else {
nodeVar0 = 1.0;
}
shadowValue = mix( 1.0, nodeVar0, render.nodeUniform18 );";

#[test]
fn the_basic_graph_matches_three() {
    let wgsl = unnumbered(&fragment(ShadowFilter::Basic));
    assert!(wgsl.contains("nodeUniform#_sampler : sampler_comparison;"));
    assert!(wgsl.contains("nodeUniform# : texture_depth_2d_array;"));
    let three =
        unnumbered(&THREE.replace("let nodeConst", "nodeVar")).replace("nodeConst", "nodeVar");
    assert_eq!(shadow_lines(&wgsl), three.lines().collect::<Vec<_>>());
}

#[test]
fn pcf_takes_every_tap_from_the_tile() {
    let wgsl = unnumbered(&fragment(ShadowFilter::Pcf));
    let taps: Vec<_> = wgsl
        .lines()
        .filter(|l| l.contains("textureSampleCompare("))
        .collect();
    assert_eq!(taps.len(), 5);
    let layer = "i32( ( ( nodeVar#.y * 2.0 ) + nodeVar#.x ) ), nodeVar#.z );";
    assert!(taps.iter().all(|tap| tap.ends_with(layer)), "{taps:#?}");
}
