//! The WGSL gate for `webgpu_rendertarget_2d-array_3d`: the four
//! `TextureHelper` materials, the two quads that fill the render targets and
//! the background, against three.js r188's own dump of the page
//! (`tests/fixtures/webgpu_rendertarget_2d-array_3d/`, verbatim output of
//! `tools/dump-webgpu.mjs`).
//!
//! [`canonical`] is the only thing between the two texts, and every rule in it
//! is a divergence listed in `docs/nodes.md` §8, as in
//! `tests/nodes_texture_wgsl.rs`: the banner, node numbering, and blank lines.

use std::collections::HashMap;

use three_rs::addons::texture_helper::{HelperTexture, TextureHelper};
use three_rs::materials::{quad_vertex_node, setup, MeshBasicNodeMaterial, SetupContext};
use three_rs::nodes::tsl::{uniform_value, vec4};
use three_rs::nodes::{NodeBuilder, NodeRef, Type};
use three_rs::renderer::RenderTargetOptions;
use three_rs::textures::{Data3DTexture, MinFilter, TextureFilter};
use three_rs::{RenderTarget, Texture};

#[path = "../examples/webgpu_rendertarget_2d-array_3d.rs"]
#[allow(dead_code)]
mod example;

const R8: wgpu::TextureFormat = wgpu::TextureFormat::R8Unorm;

fn canonical(wgsl: &str) -> String {
    let mut out: String = wgsl
        .lines()
        .filter(|line| !line.trim().is_empty())
        .map(|line| {
            if line.ends_with("- Node System") {
                "// Node System"
            } else {
                line
            }
        })
        .collect::<Vec<_>>()
        .join("\n");
    // Longest prefix first: `nodeVarying` must not be renumbered as `nodeVar`.
    for prefix in ["nodeUniform", "nodeVarying", "nodeVar", "nodeConst"] {
        let mut seen: HashMap<String, usize> = HashMap::new();
        let mut result = String::with_capacity(out.len());
        let mut rest = out.as_str();
        while let Some(at) = rest.find(prefix) {
            result.push_str(&rest[..at]);
            let after = &rest[at + prefix.len()..];
            let digits: String = after.chars().take_while(char::is_ascii_digit).collect();
            if digits.is_empty() {
                result.push_str(prefix);
                rest = after;
                continue;
            }
            let next = seen.len();
            let n = *seen.entry(digits.clone()).or_insert(next);
            result.push_str(&format!("{prefix}{n}"));
            rest = &after[digits.len()..];
        }
        result.push_str(rest);
        out = result;
    }
    out
}

/// The lines of `wgsl` from the one starting with `from` up to and including
/// the first one after it starting with `to`.
fn section(wgsl: &str, from: &str, to: &str) -> String {
    let lines: Vec<&str> = wgsl.lines().collect();
    let find = |lines: &[&str], what: &str| {
        lines
            .iter()
            .position(|l| l.trim_start().starts_with(what))
            .unwrap_or_else(|| panic!("no line starting {what:?}"))
    };
    let start = find(&lines, from);
    let end = start + find(&lines[start..], to);
    lines[start..=end].join("\n")
}

#[track_caller]
fn assert_same(generated: &str, three: &str, what: &str) {
    let (a, b) = (canonical(generated), canonical(three));
    let report: String = a
        .lines()
        .zip(b.lines())
        .filter(|(left, right)| left != right)
        .map(|(left, right)| format!("  port : {left:?}\n  three: {right:?}\n"))
        .collect();
    assert!(
        a == b,
        "{what}: generated WGSL differs from three.js r188 ({} lines against {})\n{report}",
        a.lines().count(),
        b.lines().count()
    );
}

fn colour_only() -> RenderTargetOptions {
    let mut options = RenderTargetOptions::default();
    options.depth_buffer = false;
    options
}

fn scan_array() -> Texture {
    let map = Texture::data_array(1, 1, 109, R8, vec![0; 109]);
    map.set_min_filter(MinFilter::Linear);
    map.set_mag_filter(TextureFilter::Linear);
    map
}

fn quad(output: NodeRef) -> three_rs::nodes::NodeProgram {
    let mut material = MeshBasicNodeMaterial::new();
    material.vertex_node = Some(quad_vertex_node());
    material.output_node = Some(output);
    NodeBuilder::new().build(&setup(&material, &SetupContext::default(), None))
}

fn helper(map: impl Into<HelperTexture>, output: NodeRef) -> three_rs::nodes::NodeProgram {
    let helper = TextureHelper::new(map, 10.0, 10.0, 5.45);
    let mut node = helper.node.borrow_mut();
    let material = node.payload.material_mut().unwrap();
    material.output_node = Some(output);
    NodeBuilder::new().build(&setup(material, &SetupContext::default(), None))
}

/// The declarations of the textures, and everything the fragment does.
#[track_caller]
fn assert_fragment(generated: &str, three: &str, what: &str) {
    if three.contains("// uniforms\n@binding") {
        for line in ["var nodeUniform0_sampler", "var nodeUniform0 :"] {
            let pick = |wgsl: &str| {
                wgsl.lines()
                    .find(|l| l.contains(line))
                    .unwrap_or_else(|| panic!("{what}: no {line:?}"))
                    .to_string()
            };
            assert_eq!(pick(generated), pick(three), "{what}");
        }
    }
    let (from, to) = ("// vars", "return output");
    assert_same(
        &section(generated, from, to),
        &section(three, from, to),
        what,
    );
}

/// `DataArrayTexture` and `Data3DTexture`: one channel, so the sample is `.x`.
#[test]
fn the_data_helpers_match_three() {
    let array = helper(&scan_array(), example::output_array());
    assert_fragment(
        &array.fragment_wgsl,
        include_str!("fixtures/webgpu_rendertarget_2d-array_3d/data_array.fragment.wgsl"),
        "DataArrayTexture",
    );
    // Three names the projected position after the sub-build it is made in; the
    // port leaves the prefix off, as `tests/nodes_water_wgsl.rs` notes.
    let three = include_str!("fixtures/webgpu_rendertarget_2d-array_3d/helper.vertex.wgsl")
        .replace("VERTEX_v_modelViewProjection", "v_modelViewProjection");
    for (from, to) in [
        ("// varyings", "var<private> varyings"),
        ("// flow", "return varyings"),
    ] {
        assert_same(
            &section(&array.vertex_wgsl, from, to),
            &section(&three, from, to),
            "vertex",
        );
    }

    let volume = Data3DTexture::new(vec![0; 109], 1, 1, 109, R8);
    volume.set_min_filter(MinFilter::Linear);
    volume.set_mag_filter(TextureFilter::Linear);
    assert_fragment(
        &helper(&volume, example::output_3d()).fragment_wgsl,
        include_str!("fixtures/webgpu_rendertarget_2d-array_3d/data_3d.fragment.wgsl"),
        "Data3DTexture",
    );
}

/// The two render targets: four channels.
#[test]
fn the_render_target_helpers_match_three() {
    let target = RenderTarget::new_with_options(1, 1, colour_only()).unwrap();
    target.set_depth(109);
    assert_fragment(
        &helper(&target.texture(), example::output_fbo()).fragment_wgsl,
        include_str!("fixtures/webgpu_rendertarget_2d-array_3d/target_array.fragment.wgsl"),
        "RenderTarget",
    );

    let mut options = colour_only();
    options.mag_filter = TextureFilter::Nearest;
    let target = RenderTarget::new_3d(1, 1, 109, options).unwrap();
    assert_fragment(
        &helper(&target.texture_3d().unwrap(), example::output_fbo()).fragment_wgsl,
        include_str!("fixtures/webgpu_rendertarget_2d-array_3d/target_3d.fragment.wgsl"),
        "RenderTarget3D",
    );
}

/// `texture( mapArray ).depth( uZCoord )`, and `vec4( 0 )`.
#[test]
fn the_quads_match_three() {
    let z = uniform_value(Type::F32, vec![0.0]);
    assert_fragment(
        &quad(example::output_quad(&scan_array(), z)).fragment_wgsl,
        include_str!("fixtures/webgpu_rendertarget_2d-array_3d/quad.fragment.wgsl"),
        "slice quad",
    );
    assert_fragment(
        &quad(vec4(0.0, 0.0, 0.0, 0.0)).fragment_wgsl,
        include_str!("fixtures/webgpu_rendertarget_2d-array_3d/clear.fragment.wgsl"),
        "clear quad",
    );
}

/// The first view's `backgroundNode`, up to the `backgroundIntensity` factor
/// the background material multiplies in.
#[test]
fn the_background_matches_three() {
    let mut material = MeshBasicNodeMaterial::new();
    material.color_node = Some(example::background_node(0.0, 0.0, 0.5, 0.5));
    let program = NodeBuilder::new().build(&setup(&material, &SetupContext::default(), None));
    let three = include_str!("fixtures/webgpu_rendertarget_2d-array_3d/background.fragment.wgsl");
    let expression = |wgsl: &str| {
        let from = wgsl.find("( vec3<f32>( 0.1").expect("the grey");
        let to = from + wgsl[from..].find(" * 0.1 ) )").expect("the end of it");
        canonical(&wgsl[from..to])
    };
    assert_eq!(expression(&program.fragment_wgsl), expression(three));
}
