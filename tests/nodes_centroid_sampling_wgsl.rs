//! The WGSL gate for `webgpu_centroid_sampling`: the squares' material with
//! each option of the page's selector, against three.js r188's own dumps
//! (`tests/fixtures/webgpu_centroid_sampling/`, verbatim output of
//! `tools/dump-webgpu.mjs`).
//!
//! The page starts on `normal`. The other four are dumped from a copy of it,
//! served with the tool's `--html`, whose one change is the shader the first
//! `material.colorNode` calls: `withInterpolationShader` for `centroid`,
//! `withSampleShader`, `withFlatFirstShader` and `withFlatEitherShader`.
//!
//! [`canonical`] is the only thing between the two texts, and every rule in it
//! is a divergence listed in `docs/nodes.md` §8, as in
//! `tests/nodes_texture_wgsl.rs`: the banner, node numbering, and blank lines.
//! [`fragment_text`] also sets aside the order the variables are declared in:
//! three makes a texel's variable before the one for its texture's size.

use std::collections::HashMap;

use three_rs::materials::{setup, MeshBasicNodeMaterial, SetupContext};
use three_rs::nodes::NodeBuilder;

#[path = "../examples/webgpu_centroid_sampling.rs"]
#[allow(dead_code)]
mod example;

use example::Sampling;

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

/// The flow, the functions it calls and its variables, these sorted, so that
/// [`canonical`] numbers them by first use.
fn fragment_text(wgsl: &str) -> String {
    let wgsl = canonical(wgsl);
    let flow = section(&wgsl, "// flow", "return output");
    let codes = section(&wgsl, "// codes", "@fragment");
    let vars = section(&wgsl, "// vars", "// codes");
    let text = canonical(&format!("{flow}\n{codes}\n{vars}"));
    let (rest, vars) = text.split_at(text.find("// vars").unwrap());
    let mut vars: Vec<&str> = vars.lines().collect();
    vars.sort_unstable();
    format!("{rest}{}", vars.join("\n"))
}

macro_rules! fixture {
    ($mode:literal) => {
        (
            include_str!(concat!(
                "fixtures/webgpu_centroid_sampling/",
                $mode,
                ".vertex.wgsl"
            )),
            include_str!(concat!(
                "fixtures/webgpu_centroid_sampling/",
                $mode,
                ".fragment.wgsl"
            )),
        )
    };
}

/// The varying's declaration on both sides, what is written to it, and the
/// fragment that reads it.
#[test]
fn every_sampling_matches_three() {
    let map = example::canvas_texture();
    for (name, sampling) in Sampling::ALL {
        let (vertex, fragment) = match sampling {
            Sampling::Normal => fixture!("normal"),
            Sampling::Centroid => fixture!("centroid"),
            Sampling::Sample => fixture!("sample"),
            Sampling::FlatFirst => fixture!("flat-first"),
            Sampling::FlatEither => fixture!("flat-either"),
        };
        let mut material = MeshBasicNodeMaterial::new();
        material.color_node = Some(example::color_node(&map, sampling));
        let program = NodeBuilder::new().build(&setup(&material, &SetupContext::default(), None));

        // Three names the projected position after the sub-build it is made in;
        // the port leaves the prefix off, as `tests/nodes_water_wgsl.rs` notes.
        let vertex = vertex.replace("VERTEX_v_modelViewProjection", "v_modelViewProjection");
        for (from, to) in [
            ("// varyings", "var<private> varyings"),
            ("// flow", "return varyings"),
        ] {
            assert_same(
                &section(&program.vertex_wgsl, from, to),
                &section(&vertex, from, to),
                &format!("{name}, vertex"),
            );
        }
        assert_same(
            &fragment_text(&program.fragment_wgsl),
            &fragment_text(fragment),
            &format!("{name}, fragment"),
        );
        let entry = |wgsl: &str| section(&canonical(wgsl), "fn main(", "fn main(");
        assert_eq!(entry(&program.fragment_wgsl), entry(fragment), "{name}");
    }
}
