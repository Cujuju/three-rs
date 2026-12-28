//! The WGSL gate for `webgpu_tsl_occlusion_dither`: the walls' `maskNode`,
//! and what `maskShadowNode` makes of it in the shadow pass, against three.js
//! r188's own dumps (`tests/fixtures/webgpu_tsl_occlusion_dither/`, verbatim
//! output of `tools/dump-webgpu.mjs`).
//!
//! [`canonical`] sets aside what `docs/nodes.md` §8 lists: the numbers of
//! nodes, blank lines, and three's `let nodeConstN` for a value it caches,
//! where the port assigns a `nodeVarN`.

use std::collections::HashMap;

use three_rs::materials::{setup, shadow_material, MeshBasicNodeMaterial, SetupContext};
use three_rs::nodes::tsl::boolean;
use three_rs::nodes::NodeBuilder;

#[path = "../examples/webgpu_tsl_occlusion_dither.rs"]
#[allow(dead_code)]
mod example;

const WALL: &str = include_str!("fixtures/webgpu_tsl_occlusion_dither/wall.fragment.wgsl");
const WALL_SHADOW: &str =
    include_str!("fixtures/webgpu_tsl_occlusion_dither/wall_shadow.fragment.wgsl");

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

/// The statements of `main` before `end`. See the module comment.
fn canonical(wgsl: &str, end: &str) -> String {
    let (_, main) = wgsl.split_once("// code\n").expect("the flow");
    let (statements, _) = main.split_once(end).expect("the end");
    let text: String = statements
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .map(|line| format!("{line}\n"))
        .collect();
    let text = text
        .replace("let nodeConst", "nodeConst")
        .replace("nodeConst", "nodeVar1000");
    renumber(&renumber(&text, "nodeVar"), "nodeUniform")
}

fn fragment(material: &MeshBasicNodeMaterial) -> String {
    NodeBuilder::new()
        .build(&setup(material, &SetupContext::default(), None))
        .fragment_wgsl
}

/// The whole mask: the Bayer texel, the cone and the discard.
#[test]
fn the_mask_matches_three() {
    let mut material = MeshBasicNodeMaterial::new();
    material.mask_node = Some(example::mask().0);
    assert_eq!(
        canonical(&fragment(&material), "DiffuseColor = "),
        canonical(WALL, "DiffuseColor = ")
    );
}

/// `material.maskShadowNode || material.maskNode`: the wall is cut for the
/// camera and casts its whole shadow.
#[test]
fn mask_shadow_node_replaces_mask_node_in_the_shadow_pass() {
    let mut material = MeshBasicNodeMaterial::new();
    material.mask_node = Some(example::mask().0);

    let cut = fragment(&shadow_material(&material));
    assert_eq!(
        canonical(&cut, "DiffuseColor = "),
        canonical(WALL, "DiffuseColor = ")
    );

    material.mask_shadow_node = Some(boolean(true));
    let whole = fragment(&shadow_material(&material));
    assert_eq!(
        canonical(&whole, "return output;"),
        canonical(WALL_SHADOW, "return output;")
    );

    // It says nothing about the material's own fragment.
    material.mask_node = None;
    assert!(!fragment(&material).contains("discard"));
}
