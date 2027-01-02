//! `ColorSpaceNode` against three.js' own WGSL.
//!
//! `tests/fixtures/color_space_nodes/<probe>.fragment.wgsl` is r188's fragment
//! shader for that probe of `tools/dump-pages/color_space_nodes.html`:
//!
//! ```sh
//! node tools/dump-webgpu.mjs color_space_nodes --html tools/dump-pages/color_space_nodes.html
//! ```

use three_rs::materials::{setup, MeshBasicNodeMaterial, SetupContext};
use three_rs::nodes::display::{
    color_space_to_working, convert_color_space, working_to_color_space,
};
use three_rs::nodes::tsl::{float, uv, vec4_join};
use three_rs::nodes::{NodeBuilder, NodeRef};
use three_rs::ColorSpace::*;

fn fragment(node: NodeRef) -> String {
    let mut material = MeshBasicNodeMaterial::new();
    material.fragment_node = Some(node);
    NodeBuilder::new()
        .build(&setup(&material, &SetupContext::default(), None))
        .fragment_wgsl
}

/// Renames every `{prefix}{digits}` by order of first appearance.
fn renumber(text: &str, prefixes: &[&str], to: &str) -> String {
    let mut names: Vec<&str> = Vec::new();
    let mut out = String::new();
    let mut rest = text;
    while let Some(c) = rest.chars().next() {
        let name = prefixes.iter().find_map(|prefix| {
            let digits = rest.strip_prefix(prefix)?;
            let digits = digits.bytes().take_while(u8::is_ascii_digit).count();
            (digits > 0).then(|| &rest[..prefix.len() + digits])
        });
        let Some(name) = name else {
            out.push(c);
            rest = &rest[c.len_utf8()..];
            continue;
        };
        let index = names.iter().position(|n| *n == name).unwrap_or_else(|| {
            names.push(name);
            names.len() - 1
        });
        out.push_str(&format!("{to}{index}"));
        rest = &rest[name.len()..];
    }
    out
}

/// `main`'s statements, then each function they call, in order of first use,
/// with functions, locals and varyings renumbered.
fn canonical(wgsl: &str) -> String {
    let main = &wgsl[wgsl.find("fn main(").expect("a main")..];
    let start = main.find("// flow").expect("a flow");
    let end = main.find("return output;").expect("a return");
    let mut text = main[start..end].replace("let nodeConst", "nodeConst");
    let mut bodies: Vec<(usize, &str)> = wgsl[..wgsl.len() - main.len()]
        .split("\nfn ")
        .skip(1)
        .map(|function| {
            let name = function.split([' ', '(']).next().expect("a name");
            let called = text
                .find(&format!("{name}("))
                .unwrap_or_else(|| panic!("{name} is not called"));
            let end = function.find("\n}").expect("a body's end");
            (called, &function[..end])
        })
        .collect();
    bodies.sort_unstable();
    for (_, body) in bodies {
        text.push_str(" fn ");
        text.push_str(body);
    }
    for marker in ["// flow", "// code", "// result", "// vars"] {
        text = text.replace(marker, "");
    }
    let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
    let text = renumber(&text, &["nodeConst", "nodeVarying", "nodeVar"], "v");
    renumber(&text, &["fn"], "f")
}

fn source() -> NodeRef {
    vec4_join(vec![uv(), float(0.0), float(1.0)])
}

fn assert_matches(fixture: &str, node: NodeRef) {
    let path = format!(
        "{}/tests/fixtures/color_space_nodes/{fixture}.fragment.wgsl",
        env!("CARGO_MANIFEST_DIR")
    );
    let theirs = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path}: {e}"));
    let ours = fragment(node);
    assert_eq!(canonical(&ours), canonical(&theirs), "{fixture}\n{ours}");
}

#[test]
fn color_spaces_convert_as_three_does() {
    assert_matches("srgb_to_working", color_space_to_working(source(), Srgb));
    assert_matches("working_to_srgb", working_to_color_space(source(), Srgb));
    assert_matches("p3_to_srgb", convert_color_space(source(), DisplayP3, Srgb));
    assert_matches(
        "working_to_rec2020",
        working_to_color_space(source(), LinearRec2020),
    );
}

#[test]
fn equal_spaces_and_no_space_convert_nothing() {
    for (from, to) in [(Srgb, Srgb), (NoColorSpace, Srgb), (Srgb, NoColorSpace)] {
        assert_matches("convert_same", convert_color_space(source(), from, to));
    }
}
