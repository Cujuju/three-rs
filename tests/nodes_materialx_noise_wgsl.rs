//! The WGSL gate for `webgpu_materialx_noise`: the page's colour nodes against
//! three.js r188's own dump (`tests/fixtures/webgpu_materialx_noise/`,
//! verbatim output of `tools/dump-webgpu.mjs`).
//!
//! The hexagonal tiling, `MaterialXHextile.js`, is inlined, so its whole
//! fragment is compared. The noises are calls: their arguments are compared
//! here, and the functions called in `nodes_mx_library`.
//!
//! [`canonical`] sets aside what `docs/nodes.md` §8 lists: the numbers of
//! nodes, blank lines, and three's `let nodeConstN` for a value it caches,
//! where the port assigns a `nodeVarN`.

use std::collections::HashMap;

use three_rs::materials::{setup, MeshPhysicalNodeMaterial, SetupContext};
use three_rs::nodes::{NodeBuilder, NodeRef};
use three_rs::Color;

#[path = "../examples/webgpu_materialx_noise.rs"]
#[allow(dead_code)]
mod example;

const HEXTILE: &str = include_str!("fixtures/webgpu_materialx_noise/hextile.fragment.wgsl");
/// The first `DiffuseColor = ` line of each of the page's fragments, in the
/// page's order (`grep -h 'DiffuseColor = '` over the dump).
const COLORS: &str = include_str!("fixtures/webgpu_materialx_noise/colors.wgsl");

/// `text` with each `prefix<digits>` numbered by where it first appears.
fn renumber(text: &str, prefix: &str) -> String {
    let mut seen = HashMap::new();
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find(prefix) {
        out.push_str(&rest[..at + prefix.len()]);
        rest = &rest[at + prefix.len()..];
        let digits = rest.len() - rest.trim_start_matches(|c: char| c.is_ascii_digit()).len();
        let next = seen.len();
        let n = *seen.entry(rest[..digits].to_string()).or_insert(next);
        out.push_str(&n.to_string());
        rest = &rest[digits..];
    }
    out + rest
}

/// The statements of `main` up to `DiffuseColor`'s, which takes the colour
/// node. See the module comment.
fn canonical(wgsl: &str) -> String {
    let (_, main) = wgsl.split_once("// code\n").expect("the flow");
    let at = main.find("DiffuseColor = ").expect("the colour");
    let end = at + main[at..].find('\n').expect("the end of the line");
    let statements = &main[..end];
    let text: String = statements
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .map(|line| format!("{line}\n"))
        .collect();
    let text = text
        .replace("let nodeConst", "nodeConst")
        .replace("nodeConst", "nodeVar1000")
        .replace("nodeVarying", "varying");
    ["nodeVar", "varying", "nodeUniform"]
        .iter()
        .fold(text, |text, prefix| renumber(&text, prefix))
}

fn fragment(color: NodeRef) -> String {
    let mut material = MeshPhysicalNodeMaterial::physical(Color::from_hex(0xffffff), 1.0, 0.0);
    material.color_node = Some(color);
    NodeBuilder::new()
        .build(&setup(&material, &SetupContext::default(), None))
        .fragment_wgsl
}

#[test]
fn the_hextiled_checkerboard_matches_three() {
    let (label, color) = example::noise_examples().pop().unwrap();
    assert_eq!(label, ["Hex Tiled", "checkerboard"]);
    assert_eq!(canonical(&fragment(color)), canonical(HEXTILE));
}

/// Each sphere's `DiffuseColor`: the call, its arguments and their order.
#[test]
fn every_colour_statement_matches_three() {
    let statement = |line: &str| {
        let line = line
            .trim()
            .replace("nodeVarying", "varying")
            .replace("nodeConst", "nodeVar");
        ["nodeVar", "varying", "nodeUniform", "fn"]
            .iter()
            .fold(line, |line, prefix| renumber(&line, prefix))
    };
    let examples = example::noise_examples();
    assert_eq!(examples.len(), COLORS.lines().count());
    for ((label, color), three) in examples.into_iter().zip(COLORS.lines()) {
        let wgsl = fragment(color);
        let port = wgsl.lines().find(|line| line.contains("DiffuseColor = "));
        assert_eq!(statement(port.unwrap()), statement(three), "{label:?}");
    }
}
