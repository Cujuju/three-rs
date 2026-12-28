//! The WGSL gate for `LightProbeGridVoxelBaker`, against three.js' own dumps
//! at r188 of `webgpu_baking_lightprobes` (verbatim output of
//! `tools/dump-webgpu.mjs`, in `tests/fixtures/webgpu_baking_lightprobes/`).
//!
//! `Dilate` and `PackGrid` first run on the fourth frame, which the tool does
//! not reach: those two are from `tools/dump-pages/baking_lightprobes_done.html`,
//! a copy of the page that calls `probeBaker.step()` twenty times in its first `animate()`.
//!
//! Compared are the whole bodies of `main()`, [`body`]-ized on both sides.

use std::collections::HashMap;

use three_rs::addons::lighting::{
    LightProbeGrid, LightProbeGridVoxelBaker, LightProbeGridVoxelBakerOptions,
};
use three_rs::materials::{setup, SetupContext};
use three_rs::nodes::NodeBuilder;

const TRACE: &str = include_str!(
    "fixtures/webgpu_baking_lightprobes/m01_fragment_fragment_LightProbeGridVoxelBaker_Trace.wgsl"
);
const DILATE: &str = include_str!(
    "fixtures/webgpu_baking_lightprobes/m03_fragment_fragment_LightProbeGridVoxelBaker_Dilate.wgsl"
);
const PACK: &str = include_str!(
    "fixtures/webgpu_baking_lightprobes/m04_fragment_fragment_LightProbeGridVoxelBaker_PackGrid.wgsl"
);
const PROJECT: &str = include_str!(
    "fixtures/webgpu_baking_lightprobes/m02_fragment_fragment_LightProbeGridVoxelBaker_ProjectL2SH.wgsl"
);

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

/// The page's own baker.
fn fragment(material: usize) -> String {
    let grid = LightProbeGrid::with_resolution(3.0, 3.0, 3.0, (16, 16, 16)).unwrap();
    let mut options = LightProbeGridVoxelBakerOptions::default();
    options.voxel_size = Some(3.0 / 64.0);
    options.rays = 512;
    let baker = LightProbeGridVoxelBaker::new(&grid, options).unwrap();
    NodeBuilder::new()
        .build(&setup(
            baker.materials()[material],
            &SetupContext::default(),
            None,
        ))
        .fragment_wgsl
}

#[test]
fn trace_matches_three() {
    assert_eq!(body(&fragment(0)), body(TRACE));
}

#[test]
fn project_matches_three() {
    assert_eq!(body(&fragment(1)), body(PROJECT));
}

#[test]
fn dilate_matches_three() {
    assert_eq!(body(&fragment(2)), body(DILATE));
}

#[test]
fn pack_matches_three() {
    assert_eq!(body(&fragment(3)), body(PACK));
}
