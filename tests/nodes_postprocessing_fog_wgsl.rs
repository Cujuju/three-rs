//! `webgpu_postprocessing_fog`'s two fragment stages, statement for statement
//! against the WGSL three.js r188 compiled for the page.
//!
//! `tests/fixtures/webgpu_postprocessing_fog/` holds the dump's files as
//! `tools/dump-webgpu.mjs webgpu_postprocessing_fog` wrote them. Both sides
//! go through [`canonical`], which lists every difference in spelling the
//! comparison forgives.

#[path = "../examples/webgpu_postprocessing_fog.rs"]
#[allow(dead_code)]
mod webgpu_postprocessing_fog;

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use three_rs::materials::{render_output, setup, SetupContext};
use three_rs::nodes::NodeBuilder;
use three_rs::{pass, MeshBasicNodeMaterial, PassNode, PerspectiveCamera, Scene, ToneMapping};
use webgpu_postprocessing_fog::{fog, Filter};

const RAYMARCH: &str =
    include_str!("fixtures/webgpu_postprocessing_fog/m07_fragment_fragment_RTT.wgsl");
const COMPOSITE: &str =
    include_str!("fixtures/webgpu_postprocessing_fog/m09_fragment_fragment_RenderPipeline.wgsl");

/// The identifiers of `line`, and the text between them, in order.
fn tokens(line: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let word = |c: char| c.is_alphanumeric() || c == '_';
    for c in line.chars() {
        match out.last_mut() {
            Some(last) if word(c) && last.ends_with(word) => last.push(c),
            _ => out.push(c.to_string()),
        }
    }
    out
}

fn is_numbered(token: &str, prefix: &str) -> bool {
    token
        .strip_prefix(prefix)
        .is_some_and(|n| !n.is_empty() && n.chars().all(|c| c.is_ascii_digit()))
}

/// The statements of `main()`, without what the two builders only spell
/// differently:
///
/// - three declares a value it caches once as `let nodeConstN` and the port
///   assigns a `nodeVarN`;
/// - locals, uniforms and layout functions (`fnN`) are numbered in another
///   order, so each takes the number of its first appearance;
/// - three copies a pass's sample into a second `nodeVar`, which is then the
///   only one read;
/// - three caches a red texture's sample as `textureSample( … ).x`, and the
///   port caches the `vec4` and reads `.x` of it.
fn canonical(wgsl: &str) -> Vec<String> {
    let main = &wgsl[wgsl.find("// flow").expect("main() has a flow")..];
    let mut lines: Vec<Vec<String>> = Vec::new();
    // What reads of a local stand for: a copy's source, or a sample's `.x`.
    let mut reads: HashMap<String, Vec<String>> = HashMap::new();
    for line in main.lines().map(str::trim) {
        if line.is_empty() || line.starts_with("//") {
            continue;
        }
        let line = line.strip_prefix("let ").unwrap_or(line);
        let mut line = tokens(line);
        // The assigned local keeps its name; everything after it is a read.
        let first = usize::from(is_local(&line[0]) && !line[1].starts_with('.'));
        line = line[..first]
            .iter()
            .cloned()
            .chain(
                line[first..]
                    .iter()
                    .flat_map(|token| reads.get(token).cloned().unwrap_or(vec![token.clone()])),
            )
            .collect();
        if first == 1 && line.len() == 6 && is_local(&line[4]) {
            reads.insert(line[0].clone(), vec![line[4].clone()]);
            continue;
        }
        let text = line.concat();
        if first == 1 && text.contains(" = textureSample( ") && text.ends_with(" ).x;") {
            line.truncate(line.len() - 3);
            line.push(";".into());
            reads.insert(line[0].clone(), tokens(&format!("{}.x", line[0])));
        }
        lines.push(line);
    }

    let mut names: HashMap<String, String> = HashMap::new();
    let mut counts: HashMap<&str, usize> = HashMap::new();
    lines
        .into_iter()
        .map(|line| {
            line.into_iter()
                .map(|token| {
                    let sampler = token.strip_suffix("_sampler");
                    let base = sampler.unwrap_or(&token).to_owned();
                    let kind = if is_local(&base) {
                        "local"
                    } else if is_numbered(&base, "nodeUniform") {
                        "uniform"
                    } else if is_numbered(&base, "fn") {
                        "function"
                    } else {
                        return token;
                    };
                    let name = names.entry(base).or_insert_with(|| {
                        let count = counts.entry(kind).or_default();
                        *count += 1;
                        format!("{kind}{count}")
                    });
                    format!("{name}{}", if sampler.is_some() { "_sampler" } else { "" })
                })
                .collect()
        })
        .collect()
}

fn is_local(token: &str) -> bool {
    is_numbered(token, "nodeVar") || is_numbered(token, "nodeConst")
}

/// `pass( scene, camera )` as the page's antialiased renderer leaves it: a
/// multisampled depth texture, which WGSL gives no level to measure.
fn scene_pass() -> PassNode {
    let camera = PerspectiveCamera::new(40.0, 1.6, 0.1, 100.0);
    let scene_pass = pass(
        Rc::new(RefCell::new(Scene::new())),
        Rc::new(RefCell::new(camera)),
    );
    scene_pass.depth_texture().set_multisample(true);
    scene_pass
}

fn fragment(material: &MeshBasicNodeMaterial) -> String {
    NodeBuilder::new()
        .build(&setup(material, &SetupContext::default(), None))
        .fragment_wgsl
}

fn assert_same(ours: &[String], three: &[String]) {
    for (i, (ours, three)) in ours.iter().zip(three).enumerate() {
        assert_eq!(ours, three, "statement {i}: the port's (left), three's");
    }
    assert_eq!(ours.len(), three.len(), "statement count");
}

#[test]
fn the_raymarch_matches_three() {
    let fog = fog(&scene_pass());
    let ours = canonical(&fragment(fog.low_res_fog.quad_material()));
    let mut three = canonical(RAYMARCH);
    // `getOutputType()` of a red target is `f32`; the port's quad writes a
    // `vec4` of the same value, and the target keeps its red.
    let output = three
        .iter_mut()
        .find(|line| line.starts_with("output.color"))
        .unwrap();
    let value = output
        .strip_prefix("output.color = ")
        .and_then(|v| v.strip_suffix(';'))
        .unwrap();
    *output = format!("output.color = vec4<f32>( {value} );");
    assert_same(&ours, &three);
}

/// All 25 taps of the joint bilateral filter, then `mix()` over the scene and
/// the page's ACES and sRGB output.
#[test]
fn the_upsampling_and_the_composite_match_three() {
    let scene_pass = scene_pass();
    let fog = fog(&scene_pass);
    let mut material = MeshBasicNodeMaterial::new();
    material.fragment_node = Some(render_output(
        fog.composite(&scene_pass, Filter::JointBilateral),
        ToneMapping::AcesFilmic,
    ));
    assert_same(&canonical(&fragment(&material)), &canonical(COMPOSITE));
}
