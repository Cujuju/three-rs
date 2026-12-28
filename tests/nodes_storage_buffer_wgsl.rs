//! The WGSL gate for `webgpu_storage_buffer`: its two kernels and its material
//! against three.js r188's own dump of the page
//! (`tests/fixtures/webgpu_storage_buffer/`, verbatim output of
//! `tools/dump-webgpu.mjs`).
//!
//! [`canonical`] is the only thing between the two texts, and every rule in it
//! is a divergence listed in `docs/nodes.md` §8, as in
//! `tests/nodes_texture_wgsl.rs`: the banner, the compute template's
//! `enable subgroups;` and `subgroupSize`, node numbering, and blank lines.

use std::collections::HashMap;

use three_rs::materials::{setup, MeshBasicNodeMaterial, SetupContext};
use three_rs::nodes::NodeBuilder;

#[path = "../examples/webgpu_storage_buffer.rs"]
#[allow(dead_code)]
mod example;

fn canonical(wgsl: &str) -> String {
    let mut out: String = wgsl
        .lines()
        .filter(|line| !line.trim().is_empty())
        .filter(|line| *line != "// directives" && *line != "enable subgroups;")
        .map(|line| {
            if line.ends_with("- Node System") {
                "// Node System"
            } else {
                line
            }
        })
        .collect::<Vec<_>>()
        .join("\n");
    out = out.replace(
        ",\n\t@builtin( subgroup_size ) subgroupSize : u32 ) {",
        " ) {",
    );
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

/// `computeInitOrder().compute( 32 )`: the whole module.
#[test]
fn the_init_kernel_matches_three() {
    let flow = example::compute_init(&example::array_buffer_nodes());
    let program = NodeBuilder::new().build_compute(&flow);
    assert_same(
        &program.wgsl,
        include_str!("fixtures/webgpu_storage_buffer/init.compute.wgsl"),
        "init kernel",
    );
    assert_eq!(program.dispatch, [1, 1, 1]);
}

/// `computeInvertOrder().compute( 32 )`: the whole module, with no
/// `instanceIndex >= count` return because of the barriers.
#[test]
fn the_reversing_kernel_matches_three() {
    let flow = example::compute_invert(&example::array_buffer_nodes());
    let program = NodeBuilder::new().build_compute(&flow);
    assert_same(
        &program.wgsl,
        include_str!("fixtures/webgpu_storage_buffer/invert.compute.wgsl"),
        "reversing kernel",
    );
    assert_eq!(program.dispatch, [1, 1, 1]);
}

/// The material's `colorNode`, reading all four arrays by a computed index.
#[test]
fn the_fragment_matches_three() {
    let mut material = MeshBasicNodeMaterial::new();
    material.color_node = Some(example::color_node(&example::array_buffer_nodes()));
    let flow = setup(&material, &SetupContext::default(), None);
    let program = NodeBuilder::new().build(&flow);
    let three = include_str!("fixtures/webgpu_storage_buffer/fragment.wgsl");
    for (from, to) in [("// uniforms", "// vars"), ("// flow", "DiffuseColor = ")] {
        assert_same(
            &section(&program.fragment_wgsl, from, to),
            &section(three, from, to),
            from,
        );
    }
}
