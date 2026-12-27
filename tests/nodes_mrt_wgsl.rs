//! `NodeMaterial.setup()`'s MRT branch and `MRTNode.setup()`, as WGSL: which
//! draws write an `OutputType`, and what each attachment gets when the
//! renderer's MRT, the material's, both or neither names it.
//!
//! The fixtures are the fragment stages three.js r188 generates for
//! `tools/dump-pages/mrt_gaps.html`, one `MeshBasicNodeMaterial` per case:
//!
//! ```sh
//! node tools/dump-webgpu.mjs mrt_gaps
//! ```

use three_rs::materials::{MeshBasicNodeMaterial, MrtContext, SetupContext};
use three_rs::nodes::tsl::{float, output_property, uv, vec4_join};
use three_rs::nodes::{mrt, MrtNode, NodeBuilder};
use three_rs::renderer::{RenderTarget, RenderTargetOptions};
use three_rs::Color;

/// The fragment stage of `material` drawn into a target whose attachments have
/// these names, with `renderer_mrt` set.
fn fragment(
    attachments: &[&str],
    renderer_mrt: Option<MrtNode>,
    configure: impl FnOnce(&mut MeshBasicNodeMaterial),
) -> String {
    let target = RenderTarget::new_with_options(16, 16, RenderTargetOptions::default()).unwrap();
    target.set_count(attachments.len());
    for (index, name) in attachments.iter().enumerate() {
        target.set_texture_name(index, name);
    }

    let mut material = MeshBasicNodeMaterial::new();
    material.color = Color::from_hex(0x336699);
    configure(&mut material);

    let ctx = SetupContext {
        mrt: Some(MrtContext::for_target(renderer_mrt, &target)),
        ..SetupContext::default()
    };
    let flow = three_rs::materials::setup(&material, &ctx, None);
    NodeBuilder::new().build(&flow).fragment_wgsl
}

/// The declared outputs and what is written to them: the output struct's
/// members, then every line of `main` that assigns `Output` or `output`.
///
/// The rest of the standard flow is the other fixtures' business, and its
/// variable numbering is not the MRT's.
fn outputs(wgsl: &str) -> Vec<String> {
    wgsl.lines()
        .map(str::trim)
        .filter(|line| {
            line.starts_with("struct Output")
                || line.starts_with("@location( ") && line.contains(" m")
                || line.starts_with("@location( 0 ) color")
                || line.starts_with("Output = ")
                || line.starts_with("output.")
        })
        .map(|line| line.trim_end_matches(',').to_string())
        .map(varying_as_n)
        .collect()
}

/// A varying's number is its order in the vertex stage: `nodeVarying3` → `nodeVaryingN`.
fn varying_as_n(line: String) -> String {
    let Some(at) = line.find("nodeVarying") else {
        return line;
    };
    let (head, tail) = line.split_at(at + "nodeVarying".len());
    let tail = tail.trim_start_matches(|c: char| c.is_ascii_digit());
    format!("{head}N{tail}")
}

fn glow() -> MrtNode {
    mrt(vec![("glow", float(0.75))])
}

/// Two attachments, no MRT anywhere: `needsMRT`, so the first gets `output`
/// and the second zero.
#[test]
fn several_attachments_without_an_mrt_match_three() {
    let ours = fragment(&["output", "glow"], None, |_| {});
    let three = include_str!("fixtures/mrt_gaps/none.fragment.wgsl");
    assert_eq!(outputs(&ours), outputs(three), "{ours}");
}

/// The material's `mrtNode` alone, which needs no renderer MRT.
#[test]
fn a_material_mrt_alone_matches_three() {
    let ours = fragment(&["output", "glow"], None, |m| m.mrt_node = Some(glow()));
    let three = include_str!("fixtures/mrt_gaps/material_only.fragment.wgsl");
    assert_eq!(outputs(&ours), outputs(three), "{ours}");
}

/// An attachment between two written ones that no output is named after. The
/// MRT leaves `output` out as well, which the target's first name supplies.
#[test]
fn an_interior_gap_matches_three() {
    let ours = fragment(&["output", "missing", "glow"], Some(glow()), |_| {});
    let three = include_str!("fixtures/mrt_gaps/interior_gap.fragment.wgsl");
    assert_eq!(outputs(&ours), outputs(three), "{ours}");
}

/// The same past the last written one.
#[test]
fn a_trailing_gap_matches_three() {
    let node = mrt(vec![("output", output_property()), ("glow", float(0.75))]);
    let ours = fragment(&["output", "glow", "missing"], Some(node), |_| {});
    let three = include_str!("fixtures/mrt_gaps/trailing_gap.fragment.wgsl");
    assert_eq!(outputs(&ours), outputs(three), "{ours}");
}

/// Attachments nobody named: the first texture's name is `''`, so every one of
/// them gets the material's output and the MRT's own `output` goes nowhere.
#[test]
fn unnamed_attachments_match_three() {
    let node = mrt(vec![("output", uv()), ("glow", float(0.75))]);
    let ours = fragment(&["", ""], Some(node), |_| {});
    let three = include_str!("fixtures/mrt_gaps/unnamed.fragment.wgsl");
    assert_eq!(outputs(&ours), outputs(three), "{ours}");
}

/// `material.outputNode` under an MRT is assigned to `Output` first, so every
/// member that reads `output` reads it.
#[test]
fn an_output_node_under_an_mrt_matches_three() {
    let node = mrt(vec![("glow", output_property().w())]);
    let ours = fragment(&["output", "glow"], Some(node), |m| {
        m.output_node = Some(vec4_join(vec![uv(), float(0.0), float(1.0)]));
    });
    let three = include_str!("fixtures/mrt_gaps/output_node.fragment.wgsl");
    assert_eq!(outputs(&ours), outputs(three), "{ours}");
}

/// A material's MRT over a single attachment. Three drops the `Output`
/// assignments nothing reads; the port writes them, so only the struct and
/// its member are compared.
#[test]
fn a_material_mrt_over_one_attachment_matches_three() {
    let ours = fragment(&["output"], None, |m| {
        m.mrt_node = Some(mrt(vec![("output", uv())]));
    });
    let three = include_str!("fixtures/mrt_gaps/single_target.fragment.wgsl");
    let written = |wgsl: &str| {
        let mut lines = outputs(wgsl);
        lines.retain(|line| !line.starts_with("Output = "));
        lines
    };
    assert_eq!(written(&ours), written(three), "{ours}");
}

/// A `fragmentNode` skips the branch: a plain `output.color`, whatever the MRT.
#[test]
fn a_fragment_node_takes_no_mrt_as_in_three() {
    let ours = fragment(&["output", "glow"], Some(glow()), |m| {
        m.fragment_node = Some(vec4_join(vec![uv(), float(0.0), float(1.0)]));
    });
    let three = include_str!("fixtures/mrt_gaps/fragment_node.fragment.wgsl");
    assert_eq!(outputs(&ours), outputs(three), "{ours}");
}

/// `webgpu_postprocessing_sss`'s pre-pass: an MRT into a target of one or two
/// channels. The target's format types the MRT's members and not `Output`,
/// which `output` reads as a `vec4` whatever the target is.
#[test]
fn an_mrt_into_a_narrow_target_types_only_its_members() {
    use wgpu::naga;

    for (channels, ty) in [(1, "f32"), (2, "vec2<f32>")] {
        for (reads_output, node) in [
            (true, mrt(vec![("output", output_property())])),
            (false, mrt(vec![("output", uv())])),
        ] {
            let target =
                RenderTarget::new_with_options(16, 16, RenderTargetOptions::default()).unwrap();
            match channels {
                1 => target.set_red_format(),
                _ => target.set_rg_format(),
            }
            target.set_texture_name(0, "output");
            let ctx = SetupContext {
                mrt: Some(MrtContext::for_target(Some(node), &target)),
                ..SetupContext::default()
            };
            let flow = three_rs::materials::setup(&MeshBasicNodeMaterial::new(), &ctx, None);
            let wgsl = NodeBuilder::new()
                .with_output_components(channels)
                .build(&flow)
                .fragment_wgsl;

            let what = format!("{channels} channels, reads output: {reads_output}\n{wgsl}");
            assert!(
                wgsl.contains(&format!("@location( 0 ) m0 : {ty}")),
                "{what}"
            );
            assert_eq!(
                wgsl.contains("var<private> Output : vec4<f32>;"),
                reads_output,
                "{what}"
            );
            let module = naga::front::wgsl::parse_str(&wgsl)
                .unwrap_or_else(|e| panic!("{}\n{what}", e.emit_to_string(&wgsl)));
            naga::valid::Validator::new(
                naga::valid::ValidationFlags::all(),
                naga::valid::Capabilities::empty(),
            )
            .validate(&module)
            .unwrap_or_else(|e| panic!("{e:?}\n{what}"));
        }
    }
}
