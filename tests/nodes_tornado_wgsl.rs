//! The WGSL gate for `webgpu_tsl_vfx_tornado`: what the node system generates
//! for the page's three materials against three.js' own dump at r188
//! (`node tools/dump-webgpu.mjs webgpu_tsl_vfx_tornado`), in
//! `tests/fixtures/webgpu_tsl_vfx_tornado/`: `floor` is `m02`, `emissive`
//! `m03` and `m04`, `dark` `m05` and `m06`. The floor's vertex stage has
//! nothing of the page's in it.
//!
//! [`canonical`] is the only thing between the two texts:
//!
//! - blank lines and indentation;
//! - the numbers in `nodeUniformN` / `nodeVarN` / `nodeVaryingN`, renumbered
//!   on both sides by order of first appearance;
//! - three declares a var made by assigning to what a `Fn` returned where it
//!   is made, `var nodeVarN : vec2<f32> = …`, and every other var above
//!   `// flow`. The port declares all of them above it;
//! - three's `VERTEX_` prefix on the projected position's var.

use std::collections::HashMap;

use three_rs::materials::{setup, SetupContext};
use three_rs::nodes::NodeBuilder;
use three_rs::textures::Texture;

#[path = "../examples/webgpu_tsl_vfx_tornado.rs"]
#[allow(dead_code)] // only `materials()` is called here
mod page;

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
fn canonical(wgsl: &str) -> String {
    let mut text = flow(wgsl)
        .into_iter()
        .map(|line| match line.strip_prefix("var ") {
            Some(rest) => match rest.split_once(" : vec2<f32> = ") {
                Some((name, value)) => format!("{name} = {value}"),
                None => line,
            },
            None => line,
        })
        .collect::<Vec<_>>()
        .join("\n")
        .replace("VERTEX_", "");
    for prefix in ["nodeUniform", "nodeVar", "nodeVarying"] {
        text = renumber(&text, prefix);
    }
    text
}

/// `(vertex, fragment)` of the page's `index`th material.
fn generate(index: usize) -> (String, String) {
    let (materials, _) = page::materials(&Texture::new(1, 1, None));
    let program =
        NodeBuilder::new().build(&setup(&materials[index], &SetupContext::default(), None));
    (program.vertex_wgsl, program.fragment_wgsl)
}

macro_rules! matches_three {
    ($name:ident, $material:literal, $stage:tt, $fixture:literal) => {
        #[test]
        fn $name() {
            let three = include_str!(concat!("fixtures/webgpu_tsl_vfx_tornado/", $fixture));
            assert_eq!(canonical(&generate($material).$stage), canonical(three));
        }
    };
}

matches_three!(floor_fragment_matches_three, 0, 1, "floor.fragment.wgsl");
matches_three!(emissive_vertex_matches_three, 1, 0, "emissive.vertex.wgsl");
matches_three!(
    emissive_fragment_matches_three,
    1,
    1,
    "emissive.fragment.wgsl"
);
matches_three!(dark_vertex_matches_three, 2, 0, "dark.vertex.wgsl");
matches_three!(dark_fragment_matches_three, 2, 1, "dark.fragment.wgsl");
