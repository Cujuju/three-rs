//! The WGSL gate for `webgpu_sky`: what the node system generates for
//! `SkyMesh`'s `vertexNode` and `colorNode`, and for the quad that bakes its
//! cloud noise, against three.js' own dumps of the page at r188
//! (`tests/fixtures/webgpu_sky/`, verbatim output of `tools/dump-webgpu.mjs`).
//!
//! [`canonical`] is the only thing between the two texts, and every rule in it
//! is a divergence listed in `docs/nodes.md` §8:
//!
//! - lines that are empty or only whitespace, and the empty `// directives`
//!   block;
//! - the numbers in `nodeUniformN` / `nodeVarN` / `nodeVaryingN` /
//!   `nodeConstN` / `fnN`, renumbered on both sides by order of first
//!   appearance. A `let` in two sibling blocks is two declarations: three
//!   reuses the number and the port takes the next one;
//! - three's `VERTEX_` prefix on the projected position.
//!
//! The vertex stage is compared from `// flow` to the `.z = .w` line that
//! pins the box to the far plane; the fragment from `// flow` to
//! `DiffuseColor = …`, its functions from `// codes` to `@fragment`, and its
//! two uniform structs by membership ([`members`]).

use std::collections::HashMap;

use three_rs::addons::objects::SkyMesh;
use three_rs::materials::{setup, MeshBasicNodeMaterial, SetupContext};
use three_rs::nodes::NodeBuilder;

const THREE_VERTEX: &str = include_str!("fixtures/webgpu_sky/sky.vertex.wgsl");
const THREE_FRAGMENT: &str = include_str!("fixtures/webgpu_sky/sky.fragment.wgsl");
const THREE_NOISE: &str = include_str!("fixtures/webgpu_sky/noise.fragment.wgsl");

/// Apply the rules in the module comment.
fn canonical(wgsl: &str) -> String {
    let mut out: String = wgsl
        .replace("VERTEX_", "")
        .lines()
        .filter(|line| !line.trim().is_empty())
        .filter(|line| *line != "// directives")
        .collect::<Vec<_>>()
        .join("\n");

    // Longest prefix first: `nodeVarying` must not be renumbered as `nodeVar`.
    for prefix in ["nodeUniform", "nodeVarying", "nodeVar", "nodeConst", "fn"] {
        let mut seen: HashMap<String, usize> = HashMap::new();
        let mut count = 0;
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
            // A `let` declares a new name, so two sibling blocks that each
            // declare the same temp are two of them.
            if prefix == "nodeConst" && rest[..at].ends_with("let ") {
                seen.insert(digits.clone(), count);
                count += 1;
            }
            let n = *seen.entry(digits.clone()).or_insert_with(|| {
                count += 1;
                count - 1
            });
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
    let start = lines
        .iter()
        .position(|l| l.trim_start().starts_with(from))
        .unwrap_or_else(|| panic!("no line starting {from:?}"));
    let end = start
        + lines[start..]
            .iter()
            .position(|l| l.trim_start().starts_with(to))
            .unwrap_or_else(|| panic!("no line starting {to:?} after {from:?} in\n{wgsl}"));
    lines[start..=end].join("\n")
}

#[track_caller]
fn assert_same(generated: &str, three: &str, what: &str) {
    let (a, b) = (canonical(generated), canonical(three));
    if a == b {
        return;
    }
    let mut report = String::new();
    for (i, (left, right)) in a.lines().zip(b.lines()).enumerate() {
        if left != right {
            report.push_str(&format!(
                "line {}:\n  port : {left:?}\n  three: {right:?}\n",
                i + 1
            ));
        }
    }
    if a.lines().count() != b.lines().count() {
        report.push_str(&format!(
            "line counts differ: port {} three {}\n",
            a.lines().count(),
            b.lines().count()
        ));
    }
    panic!("{what}: generated WGSL differs from three.js r188\n{report}\n--- port ---\n{a}\n");
}

fn material() -> MeshBasicNodeMaterial {
    let sky = SkyMesh::new();
    let node = sky.mesh.borrow();
    node.mesh().unwrap().material.clone().unwrap()
}

fn program() -> three_rs::nodes::NodeProgram {
    let material = material();
    let flow = setup(&material, &SetupContext::default(), None);
    NodeBuilder::new().build(&flow)
}

/// `vertexNode`: the seven varyings and `position.z = position.w`.
#[test]
fn sky_vertex_matches_three() {
    let program = program();
    assert_same(
        &section(&program.vertex_wgsl, "// flow", "v_modelViewProjection.z"),
        &section(THREE_VERTEX, "// flow", "VERTEX_v_modelViewProjection.z"),
        "sky vertex flow",
    );
}

/// The members of the struct `name` in `wgsl`, sorted: three orders them by
/// when each uniform object was created and the port by generation (§8,
/// "Render-struct member order"), so only the membership is compared.
fn members(wgsl: &str, name: &str) -> Vec<String> {
    let start = wgsl
        .find(&format!("struct {name} {{"))
        .unwrap_or_else(|| panic!("no struct {name}"));
    let body = &wgsl[start..];
    let body = &body[body.find('{').unwrap() + 1..body.find('}').unwrap()];
    let mut out: Vec<String> = body
        .split(',')
        .map(|m| {
            let (member, ty) = m.trim().split_once(" : ").unwrap();
            // `nodeUniformN` numbers follow the order, so only the type of a
            // numbered member is kept.
            if member.starts_with("nodeUniform") {
                format!("nodeUniform : {ty}")
            } else {
                format!("{member} : {ty}")
            }
        })
        .collect();
    out.sort();
    out
}

/// `colorNode`: the scattering, the sun disc behind a `bool` uniform, and the
/// cloud slab: seven nested `If`s and the four-step march.
#[test]
fn sky_fragment_matches_three() {
    let program = program();
    for group in ["renderStruct", "objectStruct"] {
        assert_eq!(
            members(&program.fragment_wgsl, group),
            members(THREE_FRAGMENT, group),
            "{group}"
        );
    }
    assert_same(
        &section(&program.fragment_wgsl, "// flow", "DiffuseColor = "),
        &section(THREE_FRAGMENT, "// flow", "DiffuseColor = "),
        "sky fragment flow",
    );
    assert_same(
        &section(&program.fragment_wgsl, "// codes", "@fragment"),
        &section(THREE_FRAGMENT, "// codes", "@fragment"),
        "sky fragment functions",
    );
}

/// `_noiseTexture`'s quad: the tiling gradient noise, written to a one-channel
/// target.
#[test]
fn sky_noise_matches_three() {
    let sky = SkyMesh::new();
    let material = sky.noise_texture().quad_material();
    let flow = setup(material, &SetupContext::default(), None);
    let program = NodeBuilder::new().with_output_components(1).build(&flow);
    assert_same(
        &section(
            &program.fragment_wgsl,
            "struct OutputStruct",
            "return output",
        ),
        &section(THREE_NOISE, "struct OutputStruct", "return output"),
        "sky noise fragment",
    );
}
