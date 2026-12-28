//! What a reversed and a logarithmic depth buffer change in the WGSL of
//! `webgpu_reversed_depth_buffer`, and what a reversed one changes elsewhere,
//! against three.js r188's modules.
//!
//! `tests/fixtures/webgpu_reversed_depth_buffer/` holds the modules of the
//! page's logarithmic output quad and of its reversed renderer, and
//! `tests/fixtures/reversed_depth/` those of `tools/dump-pages/reversed_depth.html`,
//! both as `tools/dump-webgpu.mjs` wrote them.

#[path = "wgsl/values.rs"]
mod values;

use three_rs::lights::{LightKind, ShadowFilter, ShadowFilterMap};
use three_rs::materials::phong::{LightDesc, ShadowMap};
use three_rs::materials::{quad_vertex_node, render_output, setup, SetupContext};
use three_rs::nodes::builder::{with_logarithmic_depth_buffer, with_reversed_depth_buffer};
use three_rs::nodes::tsl::{
    float, is_background_depth, is_depth_in_front, orthographic_depth_to_view_z,
    perspective_depth_to_view_z, texture_uv, uv, vec4_join,
};
use three_rs::nodes::{NodeBuilder, NodeProgram};
use three_rs::textures::{CubeDepthTexture, DepthTexture};
use three_rs::{Color, MeshBasicNodeMaterial, Texture, ToneMapping};
use values::{assert_same, computation};

macro_rules! fixture {
    ($name:literal) => {
        include_str!(concat!("fixtures/", $name, ".wgsl"))
    };
}

fn build(material: &MeshBasicNodeMaterial, context: &SetupContext) -> NodeProgram {
    NodeBuilder::new().build(&setup(material, context, None))
}

fn reversed(material: &MeshBasicNodeMaterial, context: &SetupContext) -> NodeProgram {
    with_reversed_depth_buffer(true, || build(material, context))
}

#[track_caller]
fn assert_color(ours: &str, three: &str) {
    let color = |wgsl| computation(wgsl, &["output.color"], &[]);
    assert_same(&color(ours), &color(three));
}

/// `wgsl` with the body of its one loop in the loop's place, once: the
/// comparison follows branches and no loops.
fn unrolled(wgsl: &str) -> String {
    let Some(start) = wgsl.find("for ( var i : i32 = 0; i < 5; i ++ ) {") else {
        return wgsl.to_string();
    };
    let body = start + wgsl[start..].find('{').unwrap() + 1;
    let end = body + wgsl[body..].find('}').unwrap();
    format!("{}{}{}", &wgsl[..start], &wgsl[body..end], &wgsl[end + 1..])
}

/// The page's `RenderPipeline` quad: `renderOutput( pass( scene, camera ) )`
/// under the vertex node of three's `QuadMesh`.
fn output() -> (MeshBasicNodeMaterial, SetupContext) {
    let mut material = MeshBasicNodeMaterial::new();
    material.vertex_node = Some(quad_vertex_node());
    let color = texture_uv(&Texture::new(1, 1, None), uv());
    material.fragment_node = Some(render_output(color, ToneMapping::None));
    let context = SetupContext {
        orthographic: true,
        ..SetupContext::default()
    };
    (material, context)
}

#[test]
fn a_reversed_renderer_leaves_the_depth_alone() {
    let mut material = MeshBasicNodeMaterial::new();
    material.vertex_colors = true;
    let context = SetupContext {
        vertex_color_size: 3,
        ..SetupContext::default()
    };
    let scene = reversed(&material, &context);
    assert_color(
        &scene.fragment_wgsl,
        fixture!("webgpu_reversed_depth_buffer/m09_fragment_fragment"),
    );
    let (material, context) = output();
    let quad = reversed(&material, &context);
    assert_color(
        &quad.fragment_wgsl,
        fixture!("webgpu_reversed_depth_buffer/m11_fragment_fragment_RenderPipeline"),
    );
    for program in [scene, quad] {
        assert!(!program.fragment_wgsl.contains("frag_depth"));
    }
}

/// A quad has a vertex node, so its view position is worked back from the clip
/// position.
#[test]
fn a_logarithmic_quad_writes_the_depth_of_its_clip_position() {
    let (material, context) = output();
    let quad = with_logarithmic_depth_buffer(true, || build(&material, &context));
    let varyings = ["varyings.v_clipSpace", "varyings.builtinClipSpace"];
    let three = fixture!("webgpu_reversed_depth_buffer/m06_vertex_vertex_RenderPipeline");
    assert_same(
        &computation(&quad.vertex_wgsl, &varyings, &[]),
        &computation(three, &varyings, &[]),
    );
    let outputs = ["output.depth", "output.color"];
    let three = fixture!("webgpu_reversed_depth_buffer/m07_fragment_fragment_RenderPipeline");
    assert_same(
        &computation(&quad.fragment_wgsl, &outputs, &[]),
        &computation(three, &outputs, &[]),
    );
}

/// The conversions and tests are nodes made before anybody knows the
/// renderer. The same material builds both ways, in either order.
#[test]
fn the_conversions_follow_the_renderer_that_builds_them() {
    let depth = || uv().x();
    let one_if = |test: three_rs::nodes::NodeRef| test.select(float(1.0), float(0.0));
    let mut material = MeshBasicNodeMaterial::new();
    material.fragment_node = Some(vec4_join(vec![
        perspective_depth_to_view_z(depth(), 0.5, 80.0),
        orthographic_depth_to_view_z(depth(), 0.5, 80.0),
        one_if(is_background_depth(depth())),
        one_if(is_depth_in_front(depth(), uv().y())),
    ]));
    let context = SetupContext::default();
    let usual = build(&material, &context).fragment_wgsl;
    let program = reversed(&material, &context).fragment_wgsl;
    assert_color(
        &program,
        fixture!("reversed_depth/m01_fragment_fragment_conversions"),
    );
    assert_eq!(usual, build(&material, &context).fragment_wgsl);
    for (forward, backward) in [
        (".x >= 1.0 )", ".x <= 0.0 )"),
        ("( depth < referenceDepth )", "( depth > referenceDepth )"),
    ] {
        assert!(usual.contains(forward) && !usual.contains(backward));
        assert!(program.contains(backward) && !program.contains(forward));
    }
}

/// `ShadowNode.setupShadowCoord()` takes the bias off, and
/// `getPointShadowDepthFn()` has a depth of its own, and `VSMShadowFilter`
/// compares the other way round.
#[test]
fn the_shadow_coordinates_are_reversed() {
    let mut material = MeshBasicNodeMaterial::phong(Color::from_hex(0xffffff));
    material.specular = Color::from_hex(0x111111);
    let moments = Texture::new(512, 512, None);
    moments.set_format(wgpu::TextureFormat::Rg16Float);
    for (kind, map, three) in [
        (
            LightKind::Spot,
            ShadowMap::Planar(DepthTexture::new()),
            fixture!("reversed_depth/m07_fragment_fragment_spot"),
        ),
        (
            LightKind::Point,
            ShadowMap::Cube(CubeDepthTexture::new(512)),
            fixture!("reversed_depth/m09_fragment_fragment_point"),
        ),
        (
            LightKind::Spot,
            ShadowMap::Filtered {
                map: ShadowFilterMap::Moments(moments),
                filter: ShadowFilter::Vsm,
            },
            fixture!("reversed_depth/m14_fragment_fragment_vsm"),
        ),
    ] {
        let context = SetupContext {
            lights: vec![LightDesc {
                color_node: None,
                index: 0,
                projection: None,
                kind,
                ies_map: None,
                shadow_map: Some(map),
                probe_grid: None,
            }],
            ..SetupContext::default()
        };
        let program = reversed(&material, &context);
        assert_color(&unrolled(&program.fragment_wgsl), &unrolled(three));
    }
}
