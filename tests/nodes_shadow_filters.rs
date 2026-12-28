//! The shadow filters, the `filterNode` / `shadowNode` hooks and the VSM
//! blur passes (#168), pinned against lines of three.js' own WGSL for
//! `webgpu_shadowmap_vsm` and `webgpu_shadowmap_pointlight` (dumped with
//! `tools/dump-webgpu.mjs`, see `docs/dumping.md` and `docs/nodes.md` §32).
//!
//! Every line asserted verbatim below is copied from three's dump; the rest
//! are structural checks on the filter choice. No GPU is needed.

use three_rs::lights::{
    vsm_pass_horizontal, LightKind, ShadowFilter, ShadowFilterFn, ShadowFilterMap, ShadowMapType,
};
use three_rs::materials::phong::{LightDesc, ShadowMap};
use three_rs::materials::{
    quad_vertex_node, setup, shadow_material_for, MeshBasicNodeMaterial, SetupContext, Side,
};
use three_rs::math::Color;
use three_rs::nodes::tsl::{float, vec3, vec4};
use three_rs::nodes::NodeBuilder;
use three_rs::textures::{CubeDepthTexture, DepthTexture, Texture};

fn fragment(material: &MeshBasicNodeMaterial, ctx: SetupContext, components: u32) -> String {
    let flow = setup(material, &ctx, None);
    NodeBuilder::new()
        .with_output_components(components)
        .build(&flow)
        .fragment_wgsl
}

/// One spot light at index 0 with the given shadow.
fn spot(shadow_map: ShadowMap) -> SetupContext {
    SetupContext {
        lights: vec![LightDesc {
            color_node: None,
            index: 0,
            projection: None,
            kind: LightKind::Spot,
            ies_map: None,
            shadow_map: Some(shadow_map),
            probe_grid: None,
        }],
        ..SetupContext::default()
    }
}

fn lit(filter: ShadowFilter) -> String {
    let material = MeshBasicNodeMaterial::phong(Color::from_hex(0x999999));
    fragment(
        &material,
        spot(ShadowMap::Filtered {
            map: ShadowFilterMap::Depth(DepthTexture::new()),
            filter,
        }),
        4,
    )
}

#[test]
fn pcf_soft_resolves_to_pcf() {
    assert_eq!(ShadowMapType::default(), ShadowMapType::Pcf);
    assert_eq!(ShadowMapType::PcfSoft.resolved(), ShadowMapType::Pcf);
    assert_eq!(ShadowMapType::Vsm.resolved(), ShadowMapType::Vsm);
}

#[test]
fn the_filter_follows_the_type_unless_a_filter_node_is_set() {
    assert!(matches!(
        ShadowFilter::of(ShadowMapType::Basic, None),
        ShadowFilter::Basic
    ));
    assert!(matches!(
        ShadowFilter::of(ShadowMapType::PcfSoft, None),
        ShadowFilter::Pcf
    ));
    assert!(matches!(
        ShadowFilter::of(ShadowMapType::Vsm, None),
        ShadowFilter::Vsm
    ));
    let custom = ShadowFilterFn::new(|_| float(0.5));
    assert!(matches!(
        ShadowFilter::of(ShadowMapType::Vsm, Some(&custom)),
        ShadowFilter::Custom(_)
    ));
}

#[test]
fn basic_is_one_compare_and_pcf_is_five() {
    let basic = lit(ShadowFilter::Basic);
    assert_eq!(basic.matches("textureSampleCompare(").count(), 1, "{basic}");
    assert!(!basic.contains("vogelDiskSample"), "{basic}");

    let pcf = lit(ShadowFilter::Pcf);
    assert_eq!(pcf.matches("textureSampleCompare(").count(), 5, "{pcf}");
}

#[test]
fn a_filter_node_replaces_the_taps() {
    let custom = lit(ShadowFilter::Custom(ShadowFilterFn::new(|_| float(0.25))));
    assert!(!custom.contains("textureSampleCompare("), "{custom}");
    assert!(custom.contains("0.25"), "{custom}");
}

#[test]
fn a_shadow_node_replaces_the_shadow_node() {
    let material = MeshBasicNodeMaterial::phong(Color::from_hex(0x999999));
    let wgsl = fragment(&material, spot(ShadowMap::Node(float(0.75))), 4);
    assert!(!wgsl.contains("textureSample"), "{wgsl}");
    assert!(!wgsl.contains("shadowPositionWorld"), "{wgsl}");
    assert!(wgsl.contains("0.75"), "{wgsl}");
}

#[test]
fn vsm_reads_the_moments_as_a_vec2() {
    let moments = Texture::new(256, 256, None);
    moments.set_format(wgpu::TextureFormat::Rg16Float);
    let material = MeshBasicNodeMaterial::phong(Color::from_hex(0x999999));
    let wgsl = fragment(
        &material,
        spot(ShadowMap::Filtered {
            map: ShadowFilterMap::Moments(moments),
            filter: ShadowFilter::Vsm,
        }),
        4,
    );
    assert!(!wgsl.contains("textureSampleCompare("), "{wgsl}");
    // The Chebyshev bound, remapped against light bleeding.
    assert!(wgsl.contains(" - 0.3 ) / 0.65 ), 0.0, 1.0 )"), "{wgsl}");
    let sample = wgsl
        .lines()
        .find(|line| line.contains("textureSampleLevel("))
        .expect("VSMShadowFilter samples the moments");
    assert!(sample.trim_end().ends_with(".xy, 0.0 ).xy;"), "{sample}");
}

/// One point light at index 0 whose cube shadow is read through `filter`.
fn point(filter: ShadowFilter) -> String {
    let ctx = SetupContext {
        lights: vec![LightDesc {
            color_node: None,
            index: 0,
            projection: None,
            kind: LightKind::Point,
            ies_map: None,
            shadow_map: Some(ShadowMap::Filtered {
                map: ShadowFilterMap::Cube(CubeDepthTexture::new(512)),
                filter,
            }),
            probe_grid: None,
        }],
        ..SetupContext::default()
    };
    let material = MeshBasicNodeMaterial::phong(Color::from_hex(0x999999));
    fragment(&material, ctx, 4)
}

/// The non-empty lines of `wgsl` with the generated names made anonymous:
/// `nodeVarN` / `nodeConstN` are `n`, uniforms are `u`, the two functions the
/// filter calls are `fn` (three numbers them `fn33` and `fn35`), and a `let`
/// reads as the assignment it is.
fn anonymous(wgsl: &str) -> Vec<String> {
    let mut out = Vec::new();
    for line in wgsl.lines().map(str::trim).filter(|line| !line.is_empty()) {
        let mut line = line.strip_prefix("let ").unwrap_or(line).to_string();
        for (prefix, name) in [
            ("render.nodeUniform", "u"),
            ("nodeUniform", "u"),
            ("nodeConst", "n"),
            ("nodeVar", "n"),
            ("interleavedGradientNoise", "fn"),
            ("vogelDiskSample", "fn"),
            // Neither has a layout name at r188, so the builder numbers them
            // (`fn0`, `fn1`) and the numbers depend on what else the page uses.
            ("fn", "fn"),
        ] {
            let mut parts = line.split(prefix);
            let mut renamed = parts.next().unwrap_or_default().to_string();
            for part in parts {
                renamed.push_str(name);
                renamed.push_str(part.trim_start_matches(|c: char| c.is_ascii_digit()));
            }
            line = renamed;
        }
        out.push(line);
    }
    out
}

/// `PointShadowFilter`'s body in three's `m06_fragment_fragment.wgsl` for
/// `webgpu_shadowmap_pointlight` at r188, through [`anonymous`].
const POINT_SHADOW: &str = "\
if ( ( ( ( n - u ) <= 0.0 ) && ( ( n - u ) >= 0.0 ) ) ) {
n = ( u / u.x );
n = normalize( n );
n = abs( n );
if ( ( n.x > n.z ) ) {
n = vec3<f32>( 0.0, 1.0, 0.0 );
} else {
n = vec3<f32>( 1.0, 0.0, 0.0 );
}
n = normalize( cross( n, n ) );
n = cross( n, n );
n = ( fn( fragCoord.xy ) * 6.28318530718 );
n = ( u - u );
n = ( ( u / n ) + u );
n = ( - ( ( u * u ) / ( n * length( n ) ) ) );
n = 0.0;
for ( var i : i32 = 0; i < 5; i ++ ) {
n = fn( i, 5, n );
n = ( n + ( ( ( n * vec3<f32>( n.x ) ) + ( n * vec3<f32>( n.y ) ) ) * vec3<f32>( n ) ) );
n = abs( n );
n = max( max( n.x, n.y ), n.z );
n = textureSampleCompare( u, u_sampler, vec3<f32>( ( - n.x ), n.yz ), ( n + ( n / n ) ) );
n = ( n + n );
}
n = ( n * 0.2 );";

#[test]
fn a_point_shadow_compares_each_tap_with_its_own_depth() {
    let wgsl = point(ShadowFilter::Pcf);
    let lines = anonymous(&wgsl);
    let expected: Vec<&str> = POINT_SHADOW.lines().collect();
    let start = lines
        .iter()
        .position(|line| line == expected[0])
        .unwrap_or_else(|| panic!("no frustum test in {wgsl}"));
    assert_eq!(lines[start..start + expected.len()], expected, "{wgsl}");
}

#[test]
fn a_basic_point_shadow_is_one_compare_at_the_fragments_depth() {
    let wgsl = point(ShadowFilter::Basic);
    assert_eq!(wgsl.matches("textureSampleCompare(").count(), 1, "{wgsl}");
    assert!(!wgsl.contains("vogelDiskSample"), "{wgsl}");
    assert!(!wgsl.contains("for ("), "{wgsl}");
}

/// Three's `m04_fragment_fragment_VSMHorizontal.wgsl` at r188.
#[test]
fn the_horizontal_blur_matches_three() {
    let vertical = Texture::new(256, 256, None);
    vertical.set_format(wgpu::TextureFormat::Rg16Float);
    let mut material = MeshBasicNodeMaterial::new();
    material.fragment_node = Some(vsm_pass_horizontal(1, &vertical));
    material.vertex_node = Some(quad_vertex_node());
    let wgsl = fragment(&material, SetupContext::default(), 2);
    assert!(wgsl.contains("@location( 0 ) color: vec2<f32>"), "{wgsl}");
    assert!(
        wgsl.contains("var<private> nodeVar2 : vec2<f32>;"),
        "{wgsl}"
    );
    assert!(
        wgsl.contains(
            "nodeVar2 = textureSampleLevel( nodeUniform1, nodeUniform1_sampler, ( ( fragCoord.xy + ( vec2<f32>( ( nodeVar0 + ( f32( i ) * nodeVar1 ) ), 0.0 ) * vec2<f32>( render.nodeUniform2 ) ) ) / render.nodeUniform3 ), 0.0 ).xy;"
        ),
        "{wgsl}"
    );
}

/// Three's `webgpu_shadowmap_pointlight` `m04_fragment_fragment_ShadowMaterial.wgsl`:
/// the override material inherits `alphaMap` and `alphaTest`.
#[test]
fn the_shadow_pass_inherits_alpha_map_and_alpha_test() {
    let bars = Texture::new(2, 2, Some(vec![0; 16]));
    let mut cage = MeshBasicNodeMaterial::phong(Color::from_hex(0xffffff));
    cage.side = Side::Double;
    cage.alpha_map = Some(bars);
    cage.alpha_test = 0.5;

    let shadow = shadow_material_for(&cage, ShadowMapType::Pcf);
    assert_eq!(shadow.side, Side::Double);
    let wgsl = fragment(&shadow, SetupContext::default(), 4);
    for line in [
        "DiffuseColor = vec4<f32>( 0.0, 0.0, 0.0, 1.0 );",
        "DiffuseColor.w = ( vec4<f32>( DiffuseColor.w ) * ( vec4<f32>( object.nodeUniform0 ) * nodeVar0 ) ).x;",
        "if ( ( DiffuseColor.w <= object.nodeUniform3 ) ) {",
    ] {
        assert!(wgsl.contains(line), "missing `{line}` in\n{wgsl}");
    }
    // `blending = NoBlending`: no opaque clamp after the test.
    assert!(!wgsl.contains("DiffuseColor.w = 1.0;"), "{wgsl}");
}

/// The colour's alpha shapes the shadow only of a material that uses alpha
/// (`transparent`, `alphaTest > 0` or `alphaHash`); then the map's and the
/// colour node's both count.
#[test]
fn the_colour_alpha_shapes_the_shadow_only_of_a_material_using_alpha() {
    let shadow_colour = |edit: &dyn Fn(&mut MeshBasicNodeMaterial)| {
        let mut material = MeshBasicNodeMaterial::phong(Color::from_hex(0xffffff));
        material.map = Some(Texture::new(2, 2, Some(vec![0; 16])));
        material.color_node = Some(vec4(1.0, 1.0, 1.0, 0.25));
        edit(&mut material);
        let shadow = shadow_material_for(&material, ShadowMapType::Pcf);
        let wgsl = fragment(&shadow, SetupContext::default(), 4);
        wgsl.lines()
            .find(|line| line.trim_start().starts_with("DiffuseColor = "))
            .unwrap_or_else(|| panic!("no DiffuseColor in\n{wgsl}"))
            .trim()
            .to_string()
    };
    assert_eq!(
        shadow_colour(&|_| {}),
        "DiffuseColor = vec4<f32>( 0.0, 0.0, 0.0, 1.0 );"
    );
    for edit in [
        (&|m: &mut MeshBasicNodeMaterial| m.transparent = true)
            as &dyn Fn(&mut MeshBasicNodeMaterial),
        &|m: &mut MeshBasicNodeMaterial| m.alpha_test = 0.5,
        &|m: &mut MeshBasicNodeMaterial| m.alpha_hash = true,
    ] {
        assert_eq!(
            shadow_colour(edit),
            "DiffuseColor = vec4<f32>( vec3<f32>( 0.0, 0.0, 0.0 ), ( ( 1.0 * nodeVar0.w ) * vec4<f32>( 1.0, 1.0, 1.0, 0.25 ).w ) );"
        );
    }
}

/// A caster is drawn where `castShadowPositionNode` says, else where
/// `positionNode` does.
#[test]
fn the_shadow_pass_takes_the_cast_shadow_position() {
    let assigned = |edit: &dyn Fn(&mut MeshBasicNodeMaterial)| {
        let mut material = MeshBasicNodeMaterial::phong(Color::from_hex(0xffffff));
        edit(&mut material);
        let shadow = shadow_material_for(&material, ShadowMapType::Pcf);
        let flow = setup(&shadow, &SetupContext::default(), None);
        let wgsl = NodeBuilder::new().build(&flow).vertex_wgsl;
        wgsl.lines()
            .filter_map(|line| line.trim().strip_prefix("positionLocal = "))
            .map(str::to_string)
            .collect::<Vec<_>>()
    };
    let (drawn, cast) = (vec3(1.0, 0.0, 0.0), vec3(0.0, 1.0, 0.0));
    assert_eq!(assigned(&|_| {}), ["position;"]);
    assert_eq!(
        assigned(&|m| m.position_node = Some(drawn.clone())),
        ["position;", "vec3<f32>( 1.0, 0.0, 0.0 );"]
    );
    assert_eq!(
        assigned(&|m| {
            m.position_node = Some(drawn.clone());
            m.cast_shadow_position_node = Some(cast.clone());
        }),
        ["position;", "vec3<f32>( 0.0, 1.0, 0.0 );"]
    );
}

/// VSM keeps the material's own side for the shadow pass; the other types
/// flip it (`_shadowSide`).
#[test]
fn vsm_keeps_the_side() {
    let material = MeshBasicNodeMaterial::phong(Color::from_hex(0x999999));
    assert_eq!(
        shadow_material_for(&material, ShadowMapType::Pcf).side,
        Side::Back
    );
    assert_eq!(
        shadow_material_for(&material, ShadowMapType::Vsm).side,
        Side::Front
    );
}

/// `overrideMaterial.side = material.shadowSide ?? _shadowSide[ material.side ]`,
/// or `?? material.side` for a VSM map.
#[test]
fn shadow_side_overrides_the_side_a_shadow_is_cast_from() {
    use three_rs::lights::ShadowMapType::{Pcf, Vsm};
    use three_rs::materials::{shadow_material_for, Side};

    let mut material = three_rs::MeshBasicNodeMaterial::new();
    assert_eq!(shadow_material_for(&material, Pcf).side, Side::Back);
    assert_eq!(shadow_material_for(&material, Vsm).side, Side::Front);

    for side in [Side::Front, Side::Back, Side::Double] {
        material.shadow_side = Some(side);
        for shadow_type in [Pcf, Vsm] {
            assert_eq!(shadow_material_for(&material, shadow_type).side, side);
        }
    }
}
