//! The WGSL gate for `webgpu_tsl_procedural_terrain`: what the node system
//! generates for the page's terrain material, and for the shadow pass'
//! override of it, against three.js' own dump at r188
//! (`node tools/dump-webgpu.mjs webgpu_tsl_procedural_terrain`):
//!
//! - `tests/fixtures/webgpu_tsl_procedural_terrain/terrain.*.wgsl` — `m13` and
//!   `m14`, the `MeshStandardNodeMaterial`;
//! - `tests/fixtures/webgpu_tsl_procedural_terrain/shadow.vertex.wgsl` —
//!   `m11`, `ShadowMaterial` with the terrain's `positionNode`.
//!
//! [`canonical`] is the only thing between the two texts:
//!
//! - blank lines and indentation;
//! - the numbers in `nodeUniformN` / `nodeVarN` / `nodeVaryingN` / `fnN`,
//!   renumbered on both sides by order of first appearance;
//! - a varying the vertex stage assigns: three writes
//!   `varyings.nodeVaryingN` at each assignment, the port a private
//!   `nodeVarM` that one `varyings.nodeVaryingN = nodeVarM;` copies out. Both
//!   become a `nodeVar`, and the copy is dropped;
//! - three's `VERTEX_` prefix on the projected position's var.
//!
//! The vertex stages are compared from `// flow` to the end. The fragment is
//! compared over the statements this page's nodes and geometry decide: the
//! colour node, `Roughness` (whose geometry term is `0.0`, the page having
//! deleted the `normal` attribute) and `normalView`. The lighting after it is
//! the flow every other lit rung grades.

use std::collections::HashMap;

use three_rs::lights::LightKind;
use three_rs::materials::phong::{LightDesc, ShadowMap};
use three_rs::materials::{setup, shadow_material_for, MeshBasicNodeMaterial, SetupContext};
use three_rs::nodes::NodeBuilder;
use three_rs::textures::DepthTexture;

#[path = "../examples/webgpu_tsl_procedural_terrain.rs"]
#[allow(dead_code)] // only `terrain_material()` is called here
mod page;

const THREE_VERTEX: &str =
    include_str!("fixtures/webgpu_tsl_procedural_terrain/terrain.vertex.wgsl");
const THREE_FRAGMENT: &str =
    include_str!("fixtures/webgpu_tsl_procedural_terrain/terrain.fragment.wgsl");
const THREE_SHADOW_VERTEX: &str =
    include_str!("fixtures/webgpu_tsl_procedural_terrain/shadow.vertex.wgsl");

/// The statements from `// flow` on, less blank lines and indentation.
fn flow(wgsl: &str) -> Vec<String> {
    let at = wgsl.find("// flow").expect("a flow section");
    wgsl[at..]
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .map(str::to_string)
        .collect()
}

/// `prefix` followed by digits, renumbered by order of first appearance. A
/// match inside a longer identifier is left alone.
fn renumber(text: &str, prefix: &str) -> String {
    let mut seen: HashMap<String, usize> = HashMap::new();
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find(prefix) {
        let inside = rest[..at]
            .chars()
            .next_back()
            .is_some_and(|c| c.is_ascii_alphanumeric() || c == '_');
        out.push_str(&rest[..at]);
        rest = &rest[at + prefix.len()..];
        let digits: String = rest.chars().take_while(char::is_ascii_digit).collect();
        if inside || digits.is_empty() {
            out.push_str(prefix);
            continue;
        }
        rest = &rest[digits.len()..];
        let next = seen.len();
        let n = *seen.entry(digits).or_insert(next);
        out.push_str(&format!("{prefix}{n}"));
    }
    out.push_str(rest);
    out
}

/// Apply the rules in the module comment.
fn canonical(lines: &[String]) -> String {
    let mut text = lines
        .iter()
        .filter(|line| {
            !(line.starts_with("varyings.nodeVarying")
                && line
                    .split_once(" = nodeVar")
                    .is_some_and(|(_, n)| n.trim_end_matches(';').parse::<u32>().is_ok()))
        })
        .cloned()
        .collect::<Vec<_>>()
        .join("\n")
        .replace("VERTEX_", "")
        .replace("varyings.nodeVarying", "nodeVar900")
        .replace("nodeVarying", "nodeVar900");
    for prefix in ["nodeUniform", "nodeVar", "fn"] {
        text = renumber(&text, prefix);
    }
    text
}

fn generate(material: &MeshBasicNodeMaterial, lights: Vec<LightDesc>) -> (String, String) {
    let ctx = SetupContext {
        lights,
        // `geometry.deleteAttribute( 'normal' )`.
        geometry_missing_normal: true,
        ..SetupContext::default()
    };
    let program = NodeBuilder::new().build(&setup(material, &ctx, None));
    (program.vertex_wgsl, program.fragment_wgsl)
}

/// The page's one light, casting the shadow the terrain receives.
fn sun() -> Vec<LightDesc> {
    vec![LightDesc {
        color_node: None,
        ies_map: None,
        projection: None,
        probe_grid: None,
        index: 0,
        kind: LightKind::Directional,
        shadow_map: Some(ShadowMap::Planar(DepthTexture::new())),
    }]
}

#[test]
fn terrain_vertex_matches_three() {
    let (vertex, _) = generate(&page::terrain_material().0, sun());
    assert_eq!(canonical(&flow(&vertex)), canonical(&flow(THREE_VERTEX)));
}

#[test]
fn terrain_fragment_matches_three() {
    let own = |wgsl: &str| {
        let lines = flow(wgsl);
        let color = lines
            .iter()
            .position(|line| line.starts_with("DiffuseColor = "))
            .expect("the diffuse colour");
        let mut own = lines[..=color].to_vec();
        own.extend(
            lines
                .iter()
                .filter(|line| {
                    line.starts_with("Roughness = ") || line.starts_with("normalView = ")
                })
                .cloned(),
        );
        canonical(&own)
    };
    let (_, fragment) = generate(&page::terrain_material().0, sun());
    let port = own(&fragment);
    assert_eq!(port, own(THREE_FRAGMENT));
    assert!(port.contains("Roughness = ") && port.contains("normalView = "));
}

/// `Renderer.renderObject()` gives the override material the source's
/// `positionNode`, so the terrain's own hills cast its shadows.
#[test]
fn terrain_shadow_vertex_matches_three() {
    let material = shadow_material_for(&page::terrain_material().0, Default::default());
    let (vertex, _) = generate(&material, Vec::new());
    assert_eq!(
        canonical(&flow(&vertex)),
        canonical(&flow(THREE_SHADOW_VERTEX))
    );
}
