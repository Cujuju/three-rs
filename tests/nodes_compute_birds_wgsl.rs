//! `webgpu_compute_birds`' WGSL against three's own dump of the page
//! (`tools/dump-webgpu.mjs`, three.js r188): both kernels, the bird's vertex
//! and fragment stages and the sky's.
//!
//! The graded frame runs the kernels with `deltaTime` at 0, so it says very
//! little about them; the shader text is checked here and the arithmetic in
//! `tests/renderer_compute_birds.rs`.
//!
//! The fixtures are three's modules verbatim. [`canonical`] is the only thing
//! between them and the port's output, and each rule is a divergence listed in
//! `docs/nodes.md` §8:
//!
//! - the banner and three's subgroup scaffolding;
//! - binding numbers, which differ in order and not in meaning;
//! - a temp three holds in a `let` (or, for a literal, a `const`) is a
//!   `nodeVarN` here unless the source asked for `toConst()`, so both are one
//!   name and the `// vars` declarations are left out;
//! - three names the value it wrote to `output` once more
//!   (`let nodeConst4 = nodeVar7;`), and prefixes the vertex stage's
//!   `modelViewProjection` temp with `VERTEX_`;
//! - the numbers of counters three has been running for the whole page;
//! - blank lines.
//!
//! The render stages are compared from `// code` on: the port shares one
//! uniform block between both stages where three writes one per stage.

use std::collections::HashMap;

use three_rs::materials::{setup, SetupContext};
use three_rs::nodes::tsl::InstanceEntry;
use three_rs::nodes::{NodeBuilder, NodeProgram};
use three_rs::{Color, Fog, MeshBasicNodeMaterial, SceneFog};

#[path = "../examples/webgpu_compute_birds.rs"]
#[allow(dead_code)]
mod example;

/// Replace every `prefix<digits>` in `line` by what `name` makes of the digits.
fn rename(line: &str, prefix: &str, mut name: impl FnMut(&str) -> String) -> String {
    let mut out = String::with_capacity(line.len());
    let mut rest = line;
    while let Some(at) = rest.find(prefix) {
        out.push_str(&rest[..at]);
        let after = &rest[at + prefix.len()..];
        let digits = after.len() - after.trim_start_matches(|c: char| c.is_ascii_digit()).len();
        out.push_str(&name(&after[..digits]));
        rest = &after[digits..];
    }
    out + rest
}

/// See the module comment.
fn canonical(wgsl: &str) -> String {
    let wgsl = wgsl
        .replace(
            "// Three.js r188 - Node System",
            "// three-rs - Node System",
        )
        .replace("enable subgroups;\n", "")
        .replace(
            ",\n\t@builtin( subgroup_size ) subgroupSize : u32 ) {",
            " ) {",
        )
        .replace("VERTEX_v_", "v_");

    // A `let` in each of two arms may share a number: a definition is a new
    // name, whatever its number was before.
    let mut temps = 0;
    let mut names: HashMap<String, String> = HashMap::new();
    let mut uniforms: HashMap<String, usize> = HashMap::new();
    let mut varyings: HashMap<String, usize> = HashMap::new();
    let mut out = String::new();
    for line in wgsl.lines() {
        if line.trim().is_empty() || line.starts_with("var<private> nodeVar") {
            continue;
        }
        let mut line = match line.find("@binding( ") {
            Some(at) => format!(
                "{}{}",
                &line[..at],
                line[at..].split_once(") ").expect("a binding").1
            ),
            None => line.to_string(),
        };
        let statement = line.trim_start().to_string();
        let definition = ["let nodeConst", "const nodeConst"]
            .iter()
            .find_map(|keyword| statement.strip_prefix(keyword))
            .and_then(|rest| rest.split_once(" = "));
        if let Some((number, value)) = definition {
            let key = format!("nodeConst{number}");
            let value = value.trim_end_matches(';');
            let alias = value
                .strip_prefix("nodeVar")
                .is_some_and(|digits| digits.chars().all(|c| c.is_ascii_digit()));
            if alias {
                let name = names[value].clone();
                names.insert(key, name);
                continue;
            }
            names.remove(&key);
            line = line.replacen("let ", "", 1).replacen("const ", "", 1);
        }
        line = rename(&line, "nodeUniform", |digits| {
            let next = uniforms.len();
            format!("u{}", uniforms.entry(digits.to_string()).or_insert(next))
        });
        line = rename(&line, "nodeVarying", |digits| {
            let next = varyings.len();
            format!("v{}", varyings.entry(digits.to_string()).or_insert(next))
        });
        for prefix in ["nodeVar", "nodeConst"] {
            line = rename(&line, prefix, |digits| {
                names
                    .entry(format!("{prefix}{digits}"))
                    .or_insert_with(|| {
                        temps += 1;
                        format!("t{temps}")
                    })
                    .clone()
            });
        }
        out.push_str(&line);
        out.push('\n');
    }
    out
}

#[track_caller]
fn assert_same(generated: &str, three: &str, what: &str) {
    let (a, b) = (canonical(generated), canonical(three));
    let first = a.lines().zip(b.lines()).find(|(a, b)| a != b);
    assert!(
        a == b,
        "{what}: generated WGSL differs from three.js r188, first at {first:#?}\n--- port\n{a}\n--- three\n{b}"
    );
}

/// The entry point's statements.
#[track_caller]
fn flow(wgsl: &str) -> &str {
    wgsl.split_once("\t// code\n").expect("a flow").1
}

fn flock() -> example::Flock {
    let zeros = vec![0.0; example::BIRDS * 3];
    example::Flock::new(&zeros, &zeros)
}

/// The material under the page's fog.
fn build(material: &MeshBasicNodeMaterial, instance: Option<InstanceEntry>) -> NodeProgram {
    let fog: SceneFog = Fog::new(Color::from_hex(0xffffff), 700.0, 3000.0).into();
    let context = SetupContext {
        instanced: instance.is_some(),
        instance,
        ..SetupContext::default()
    };
    NodeBuilder::new().build(&setup(material, &context, Some(&fog.node())))
}

fn build_bird() -> NodeProgram {
    build(
        &flock().bird_material(),
        Some(InstanceEntry::new(example::BIRDS, 1, false, false)),
    )
}

#[test]
fn birds_velocity_matches_three() {
    let program = NodeBuilder::new().build_compute(&flock().compute_velocity);
    assert_same(
        &program.wgsl,
        include_str!("fixtures/webgpu_compute_birds/velocity.compute.wgsl"),
        "Birds Velocity",
    );
    assert_eq!(program.dispatch, [128, 1, 1]);
}

#[test]
fn birds_position_matches_three() {
    let program = NodeBuilder::new().build_compute(&flock().compute_position);
    assert_same(
        &program.wgsl,
        include_str!("fixtures/webgpu_compute_birds/position.compute.wgsl"),
        "Birds Position",
    );
    assert_eq!(program.dispatch, [128, 1, 1]);
}

#[test]
fn bird_vertex_matches_three() {
    assert_same(
        flow(&build_bird().vertex_wgsl),
        flow(include_str!(
            "fixtures/webgpu_compute_birds/bird.vertex.wgsl"
        )),
        "the bird's vertex stage",
    );
}

/// The fog needs `positionView`, which a material with a `vertexNode` gets
/// back from the interpolated clip-space position.
#[test]
fn bird_fragment_matches_three() {
    let fragment = build_bird().fragment_wgsl;
    assert!(
        fragment.contains("fn main( @location( 0 ) v_clipSpace : vec4<f32> ) -> OutputStruct {"),
        "{fragment}"
    );
    assert_same(
        flow(&fragment),
        flow(include_str!(
            "fixtures/webgpu_compute_birds/bird.fragment.wgsl"
        )),
        "the bird's fragment stage",
    );
}

#[test]
fn sky_matches_three() {
    let program = build(&example::sky_material(), None);
    assert_same(
        flow(&program.vertex_wgsl),
        flow(include_str!(
            "fixtures/webgpu_compute_birds/sky.vertex.wgsl"
        )),
        "the sky's vertex stage",
    );
    assert_same(
        flow(&program.fragment_wgsl),
        flow(include_str!(
            "fixtures/webgpu_compute_birds/sky.fragment.wgsl"
        )),
        "the sky's fragment stage",
    );
}
