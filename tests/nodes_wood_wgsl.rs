//! The WGSL gate for `webgpu_tsl_wood`: what the node system generates for
//! `WoodNodeMaterial`'s grain and for the page's grid, against three.js' own
//! dump at r188 (`node tools/dump-webgpu.mjs webgpu_tsl_wood`):
//!
//! - `tests/fixtures/webgpu_tsl_wood/raw.fragment.wgsl` — `m10`, the program
//!   of the ten raw woods, whose clear coat is a uniform;
//! - `tests/fixtures/webgpu_tsl_wood/coated.fragment.wgsl` — `m12`, the
//!   program of the other thirty-one, whose clear coat is the constant 1;
//! - `tests/fixtures/webgpu_tsl_wood/grid.fragment.wgsl` — `m14`, the grid.
//!
//! The grain is compared from `// flow` to `DiffuseColor`, the grid to the end
//! of the shader. [`canonical`] is the only thing between the two texts:
//!
//! - blank lines and indentation;
//! - the numbers in `nodeUniformN` / `nodeVarN` / `fnN`, renumbered on both
//!   sides by order of first appearance;
//! - the numbers in `nodeConstN`, renumbered by order of declaration within
//!   the block that declares them: three starts again at the enclosing block's
//!   count in each branch of an `if`, the port counts on;
//! - three's `VERTEX_` prefix on the projected position's var.

use std::collections::HashMap;

use three_rs::addons::materials::{Finish, WoodGenus, WoodNodeMaterial};
use three_rs::materials::environment::Environment;
use three_rs::materials::{setup, MeshBasicNodeMaterial, SetupContext};
use three_rs::nodes::pmrem_node::PmremEnvironment;
use three_rs::nodes::NodeBuilder;
use three_rs::textures::Texture;

#[path = "../examples/webgpu_tsl_wood.rs"]
#[allow(dead_code)] // only `grid_material()` is called here
mod page;

const THREE_RAW: &str = include_str!("fixtures/webgpu_tsl_wood/raw.fragment.wgsl");
const THREE_COATED: &str = include_str!("fixtures/webgpu_tsl_wood/coated.fragment.wgsl");
const THREE_GRID: &str = include_str!("fixtures/webgpu_tsl_wood/grid.fragment.wgsl");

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

/// `prefix` followed by digits, with the digits put through `number`. A match
/// inside a longer identifier is left alone.
fn renumber(text: &str, prefix: &str, mut number: impl FnMut(&str) -> usize) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find(prefix) {
        let inside = rest[..at]
            .chars()
            .next_back()
            .is_some_and(|c| c.is_ascii_alphanumeric() || c == '_');
        out.push_str(&rest[..at]);
        rest = &rest[at + prefix.len()..];
        let digits = rest
            .find(|c: char| !c.is_ascii_digit())
            .unwrap_or(rest.len());
        out.push_str(prefix);
        if inside || digits == 0 {
            continue;
        }
        out.push_str(&number(&rest[..digits]).to_string());
        rest = &rest[digits..];
    }
    out.push_str(rest);
    out
}

/// Apply the rules in the module comment.
fn canonical(lines: &[String]) -> String {
    let mut blocks: Vec<HashMap<String, usize>> = vec![HashMap::new()];
    let mut declared = 0;
    let mut text = String::new();
    for line in lines {
        if line.starts_with('}') && blocks.len() > 1 {
            blocks.pop();
        }
        // The right-hand side reads the names as they were before it.
        let (left, right) = match line.split_once(" = ") {
            Some((left, right)) if left.starts_with("let nodeConst") => (Some(left), right),
            _ => (None, line.as_str()),
        };
        let right = renumber(right, "nodeConst", |n| {
            *blocks
                .iter()
                .rev()
                .find_map(|block| block.get(n))
                .unwrap_or_else(|| panic!("nodeConst{n} is read before it is declared: {line}"))
        });
        if let Some(left) = left {
            let n = left.trim_start_matches("let nodeConst").to_string();
            blocks.last_mut().unwrap().insert(n, declared);
            text.push_str(&format!("let nodeConst{declared} = "));
            declared += 1;
        }
        text.push_str(&right);
        text.push('\n');
        if line.ends_with('{') {
            blocks.push(HashMap::new());
        }
    }

    text = text.replace("VERTEX_", "");
    for prefix in ["nodeUniform", "nodeVar", "fn"] {
        let mut seen: HashMap<String, usize> = HashMap::new();
        text = renumber(&text, prefix, |n| {
            let next = seen.len();
            *seen.entry(n.to_string()).or_insert(next)
        });
    }
    text
}

fn fragment(material: &MeshBasicNodeMaterial) -> String {
    let hdr = PmremEnvironment::from_equirectangular(&Texture::new(1, 1, None));
    let ctx = SetupContext {
        environment: Some(Environment::Pmrem(hdr.handle())),
        ..SetupContext::default()
    };
    NodeBuilder::new()
        .build(&setup(material, &ctx, None))
        .fragment_wgsl
}

/// The page's grain, and the statement that sets the coat's strength.
fn grain(wgsl: &str) -> (String, String) {
    let lines = flow(wgsl);
    let end = lines
        .iter()
        .position(|line| line.starts_with("DiffuseColor = "))
        .expect("the diffuse colour");
    let clearcoat = lines
        .iter()
        .find(|line| line.starts_with("Clearcoat = "))
        .expect("the clear coat");
    (
        canonical(&lines[..=end]),
        renumber(clearcoat, "nodeUniform", |_| 0),
    )
}

#[test]
fn the_raw_grain_matches_three() {
    let wood = WoodNodeMaterial::from_preset(WoodGenus::Teak, Finish::Raw);
    let port = grain(&fragment(&wood.material));
    assert_eq!(port, grain(THREE_RAW));
    assert_eq!(port.1, "Clearcoat = object.nodeUniform0;");
}

#[test]
fn the_coated_grain_matches_three() {
    let wood = WoodNodeMaterial::from_preset(WoodGenus::Cedar, Finish::Semigloss);
    let port = grain(&fragment(&wood.material));
    assert_eq!(port, grain(THREE_COATED));
    assert_eq!(port.1, "Clearcoat = 1.0;");
}

/// Three's grain is a module constant, so forty-one materials are two
/// programs; a graph per material would be forty-one.
#[test]
fn every_wood_with_a_coat_is_one_program() {
    let teak = WoodNodeMaterial::from_preset(WoodGenus::Teak, Finish::Gloss);
    let maple = WoodNodeMaterial::from_preset(WoodGenus::Maple, Finish::Matte);
    assert_eq!(fragment(&teak.material), fragment(&maple.material));
}

#[test]
fn the_grid_matches_three() {
    let port = fragment(&page::grid_material());
    assert_eq!(canonical(&flow(&port)), canonical(&flow(THREE_GRID)));
}
