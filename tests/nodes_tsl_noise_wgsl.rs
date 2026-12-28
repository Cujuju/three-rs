//! The WGSL gate for `webgpu_tsl_noise_smoothing`: the generating quad, both
//! passes of the blur and the display quad, against three.js r188's own dumps
//! (`tests/fixtures/webgpu_tsl_noise_smoothing/`, verbatim output of
//! `tools/dump-webgpu.mjs`).
//!
//! The generating quad is the gate on `hierarchicalHashedWeyl()`.
//!
//! What [`canonical`] sets aside is listed in `docs/nodes.md` §8: the numbers
//! of nodes and functions, blank lines, the declarations of variables, and
//! three's `let nodeConstN` for a value it caches, where the port assigns a
//! `nodeVarN` or, for a conversion, writes it out again. One more is this
//! page's: three's `Fn`, inlined in both branches of a `select()`, keeps its
//! variables' names in the second branch, and the port's takes new ones, so
//! each branch is numbered by itself.

use std::collections::HashMap;

use three_rs::materials::{setup, MeshBasicNodeMaterial, SetupContext};
use three_rs::nodes::display::{gaussian_blur, GaussianBlurOptions};
use three_rs::nodes::tsl::uniform_settable;
use three_rs::nodes::{NodeBuilder, NodeRef, Type};
use three_rs::renderer::RenderTargetOptions;
use three_rs::textures::{TextureFilter, TextureType};
use three_rs::RenderTarget;

#[path = "../examples/webgpu_tsl_noise_smoothing.rs"]
#[allow(dead_code)]
mod example;

use example::{compute_node, output, Noise, Uniforms};

/// `text` with each `prefix<digits>` numbered by its place in `seen`.
fn renumber(text: &str, prefix: &str, seen: &mut HashMap<String, usize>) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find(prefix) {
        out.push_str(&rest[..at + prefix.len()]);
        rest = &rest[at + prefix.len()..];
        let digits: String = rest.chars().take_while(char::is_ascii_digit).collect();
        if digits.is_empty() {
            continue;
        }
        let next = seen.len();
        let n = *seen.entry(digits.clone()).or_insert(next);
        out.push_str(&n.to_string());
        rest = &rest[digits.len()..];
    }
    out + rest
}

/// Three's `let`s the way the port writes the same values: a conversion is
/// written out where it is read, anything else is assigned to a variable.
fn lets_as_vars(function: &str) -> String {
    let mut out = String::new();
    let mut conversions: Vec<(String, String)> = Vec::new();
    for line in function.lines() {
        let mut line = line.to_string();
        for (name, value) in &conversions {
            line = line.replace(&format!("{name} "), &format!("{value} "));
        }
        if let Some((name, value)) = line
            .trim_start()
            .strip_prefix("let ")
            .and_then(|rest| rest.strip_suffix(';'))
            .and_then(|rest| rest.split_once(" = "))
        {
            if value.starts_with("u32( ") {
                conversions.push((name.to_string(), value.to_string()));
                continue;
            }
            line = format!("{name} = {value};");
        }
        out.push_str(&line.replace("nodeConst", "nodeVar1000"));
        out.push('\n');
    }
    out
}

/// One function: its lines, trimmed, without its declarations.
fn canonical_function(function: &str) -> String {
    let text: String = lets_as_vars(function)
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with("var nodeVar"))
        .map(|line| format!("{line}\n"))
        .collect();
    let mut seen = HashMap::new();

    // What is outside of the branches first, so that both agree on the
    // variables they share with it. Only the generating quad has the select.
    let Some(from) = text.find("if ( ( object.") else {
        return renumber(&text, "nodeVar", &mut seen);
    };
    let to = text.find("// result").expect("the result");
    let (head, branches, tail) = (&text[..from], &text[from..to], &text[to..]);
    let mut depth = 0;
    let mut at = 0;
    let mut middle = None;
    for line in branches.lines() {
        if line == "} else {" && depth == 1 {
            middle = Some(at);
        } else if line.ends_with('{') && !line.starts_with('}') {
            depth += 1;
        } else if line == "}" {
            depth -= 1;
        }
        at += line.len() + 1;
    }
    let (first, second) = branches.split_at(middle.expect("the outer else"));
    let head = renumber(head, "nodeVar", &mut seen);
    let tail = renumber(tail, "nodeVar", &mut seen);
    let first = renumber(first, "nodeVar", &mut seen.clone());
    let second = renumber(second, "nodeVar", &mut seen);
    format!("{head}{first}{second}{tail}")
}

/// The functions of a fragment module, `main` last. See the module comment.
fn canonical(wgsl: &str) -> String {
    // The port writes the builtins of `main` before its varyings.
    let wgsl = &wgsl.replace(
        "main( @location( 0 ) nodeVarying0 : vec2<f32>,\n\t@builtin( position ) fragCoord : vec4<f32> )",
        "main( @builtin( position ) fragCoord : vec4<f32>,\n\t@location( 0 ) nodeVarying0 : vec2<f32> )",
    );
    let (_, codes) = wgsl.split_once("// codes").expect("the codes");
    let text: String = codes
        .split("\nfn ")
        .map(|function| canonical_function(&format!("fn {function}")))
        .collect();
    let text = renumber(&text, "nodeUniform", &mut HashMap::new());
    let text = renumber(&text, "nodeVarying", &mut HashMap::new());
    renumber(&text, "fn", &mut HashMap::new())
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

/// One of the page's `targets`.
fn target() -> RenderTarget {
    let mut options = RenderTargetOptions::default();
    options.texture_type = TextureType::Float;
    options.min_filter = TextureFilter::Nearest;
    options.mag_filter = TextureFilter::Nearest;
    options.depth_buffer = false;
    RenderTarget::new_with_options(400, 250, options).unwrap()
}

#[track_caller]
fn assert_material(material: &MeshBasicNodeMaterial, three: &str, what: &str) {
    let program = NodeBuilder::new().build(&setup(material, &SetupContext::default(), None));
    assert_same(&program.fragment_wgsl, three, what);
}

fn quad(fragment_node: NodeRef) -> MeshBasicNodeMaterial {
    let mut material = MeshBasicNodeMaterial::new();
    material.fragment_node = Some(fragment_node);
    material
}

#[test]
fn the_generating_quad_matches_three() {
    let uniforms = Uniforms {
        mode: uniform_settable(Type::F32, vec![0.0]).0,
        index: uniform_settable(Type::U32, vec![0.0]).0,
        blend: uniform_settable(Type::F32, vec![1.0]).0,
    };
    assert_material(
        &quad(compute_node(
            &target().texture(),
            &uniforms,
            Noise::HierarchicalHashedWeyl,
        )),
        include_str!("fixtures/webgpu_tsl_noise_smoothing/generate.fragment.wgsl"),
        "generate",
    );
}

/// The blur of a float map keeps the map's type, so neither pass may merge
/// its taps: the horizontal one reads an unfiltered texture, the vertical one
/// a filtered `rgba32float`.
#[test]
fn the_blur_and_the_display_quad_match_three() {
    let blur = gaussian_blur(&target().texture(), None, 0, GaussianBlurOptions::default());
    let quads = blur.quad_materials();
    assert_material(
        quads[0],
        include_str!("fixtures/webgpu_tsl_noise_smoothing/blur_horizontal.fragment.wgsl"),
        "horizontal",
    );
    assert_material(
        quads[1],
        include_str!("fixtures/webgpu_tsl_noise_smoothing/blur_vertical.fragment.wgsl"),
        "vertical",
    );
    assert_material(
        &quad(output(blur.node().x())),
        include_str!("fixtures/webgpu_tsl_noise_smoothing/display.fragment.wgsl"),
        "display",
    );
}
