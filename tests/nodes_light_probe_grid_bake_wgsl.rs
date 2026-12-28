//! The WGSL gate for `LightProbeGrid.bake()`, against three.js' own dumps at
//! r188 of `webgpu_lightprobes` (verbatim output of `tools/dump-webgpu.mjs`, in
//! `tests/fixtures/webgpu_lightprobes/`): `m05` projects the captured faces of
//! 32 texels onto the spherical harmonics, and `m06` to `m12` pack the seven
//! vectors of the atlas.
//!
//! Compared are the whole bodies of `main()`, [`body`]-ized on both sides.

use std::collections::HashMap;

use three_rs::addons::lighting::light_probe_grid_bake_materials;
use three_rs::materials::{setup, SetupContext};
use three_rs::nodes::NodeBuilder;

const FIXTURES: [&str; 8] = [
    include_str!("fixtures/webgpu_lightprobes/m05_fragment_fragment.wgsl"),
    include_str!("fixtures/webgpu_lightprobes/m06_fragment_fragment.wgsl"),
    include_str!("fixtures/webgpu_lightprobes/m07_fragment_fragment.wgsl"),
    include_str!("fixtures/webgpu_lightprobes/m08_fragment_fragment.wgsl"),
    include_str!("fixtures/webgpu_lightprobes/m09_fragment_fragment.wgsl"),
    include_str!("fixtures/webgpu_lightprobes/m10_fragment_fragment.wgsl"),
    include_str!("fixtures/webgpu_lightprobes/m11_fragment_fragment.wgsl"),
    include_str!("fixtures/webgpu_lightprobes/m12_fragment_fragment.wgsl"),
];

fn renumber(wgsl: &str, prefix: &str) -> String {
    let mut seen: HashMap<String, usize> = HashMap::new();
    let mut parts = wgsl.split(prefix);
    let mut out = parts.next().unwrap_or_default().to_string();
    for part in parts {
        let digits: String = part.chars().take_while(char::is_ascii_digit).collect();
        out.push_str(prefix);
        if !digits.is_empty() {
            let next = seen.len();
            let n = *seen.entry(digits.clone()).or_insert(next);
            out.push_str(&n.to_string());
        }
        out.push_str(&part[digits.len()..]);
    }
    out
}

/// Take temporaries that hold the same read of a texture, or its dimensions,
/// for one: in a scope that cannot see the first one three.js assigns the same
/// temporary again, where the port takes a new one.
fn merge_texture_reads(wgsl: &str) -> String {
    let mut first: HashMap<&str, &str> = HashMap::new();
    let mut out = wgsl.to_string();
    for line in wgsl.lines() {
        if let Some((name, read)) = line.split_once(" = texture") {
            let merged = *first.entry(read).or_insert(name);
            for end in [" ", ".", ")", ",", ";"] {
                out = out.replace(&format!("{name}{end}"), &format!("{merged}{end}"));
            }
        }
    }
    out
}

/// `var nodeVarN : T = value;`, which is how three.js writes a `toVar()` in the
/// flow of a function it inlines, as the assignment the port writes.
fn undeclare(line: &str) -> String {
    match line
        .strip_prefix("var nodeVar")
        .and_then(|l| l.split_once(" : "))
    {
        Some((number, rest)) => {
            let (_, value) = rest.split_once(" = ").unwrap();
            format!("nodeVar{number} = {value}")
        }
        None => line.to_string(),
    }
}

/// The statements of `main()`: indentation and blank lines dropped, uniforms,
/// functions and temporaries renumbered by first appearance, a temporary
/// three.js r188 declares as `let nodeConstN` taken for the `nodeVarN` the port
/// assigns (`docs/nodes.md` §8), and [`undeclare`] and [`merge_texture_reads`].
fn body(wgsl: &str) -> String {
    let start = wgsl.find("fn main(").expect("a main function");
    let section = wgsl[start..]
        .lines()
        .skip(1)
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with("//"))
        .map(undeclare)
        .collect::<Vec<_>>()
        .join("\n")
        .replace("let nodeConst", "nodeConst")
        .replace("nodeConst", "nodeVar9999");
    let section = renumber(&renumber(&section, "nodeUniform"), " fn");
    renumber(&merge_texture_reads(&section), "nodeVar")
}

/// The page's own bake.
#[test]
fn bake_matches_three() {
    let materials = light_probe_grid_bake_materials(32, (6, 6, 6)).unwrap();
    assert_eq!(materials.len(), FIXTURES.len());
    for (index, (material, three)) in materials.iter().zip(FIXTURES).enumerate() {
        let port = NodeBuilder::new()
            .build(&setup(material, &SetupContext::default(), None))
            .fragment_wgsl;
        assert_eq!(body(&port), body(three), "m{:02}", index + 5);
    }
}
