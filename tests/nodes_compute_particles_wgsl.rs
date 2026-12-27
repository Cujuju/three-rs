//! The compute particle pages' WGSL against three.js r188's own dumps of them
//! (`tools/dump-webgpu.mjs`), which are in `tests/fixtures/<page>/` verbatim.
//!
//! What a kernel stores is not visible in one graded frame at time zero, so
//! the text of each kernel is compared whole, declarations and bindings
//! included. [`canonical`] is all that stands between the two, and it covers
//! the divergences `tests/nodes_compute_wgsl.rs` lists: the banner, the
//! subgroup parameter, the counters in generated names, and three's `let` for
//! a temp the port assigns to a var.

use std::collections::HashMap;

use three_rs::materials::{setup, MeshBasicNodeMaterial, SetupContext};
use three_rs::nodes::builder::with_alpha_to_coverage_samples;
use three_rs::nodes::{ComputeFlow, NodeBuilder, NodeProgram};

#[path = "../examples/webgpu_compute_particles.rs"]
#[allow(dead_code)]
mod particles;

/// Renumber the generated names by first appearance and drop what the port
/// does not write. Declarations of temps go, and with them the blank lines, as
/// a `let` has none.
fn canonical(wgsl: &str) -> String {
    let mut out = wgsl
        .replace("Three.js r188 - Node System", "three-rs - Node System")
        .replace("enable subgroups;\n", "")
        .replace(
            ",\n\t@builtin( subgroup_size ) subgroupSize : u32 ) {",
            " ) {",
        )
        .replace("\tlet nodeConst", "\tnodeConst")
        .lines()
        .map(str::trim_end)
        .filter(|line| {
            let line = line.trim_start();
            !line.is_empty()
                && !line.starts_with("var<private> nodeVar")
                && !line.starts_with("var nodeVar")
        })
        .map(|line| format!("{line}\n"))
        .collect::<String>()
        // Kept apart from the vars three numbers from 0 beside them.
        .replace("nodeConst", "nodeVar9999");

    // Longest prefix first: `nodeVarying` must not be renumbered as `nodeVar`.
    for prefix in ["nodeUniform", "nodeVarying", "nodeVar", "fn"] {
        let mut seen: HashMap<String, usize> = HashMap::new();
        let mut result = String::with_capacity(out.len());
        let mut rest = out.as_str();
        while let Some(at) = rest.find(prefix) {
            result.push_str(&rest[..at + prefix.len()]);
            rest = &rest[at + prefix.len()..];
            let digits: String = rest.chars().take_while(char::is_ascii_digit).collect();
            if !digits.is_empty() {
                let next = seen.len();
                result.push_str(&seen.entry(digits.clone()).or_insert(next).to_string());
                rest = &rest[digits.len()..];
            }
        }
        result.push_str(rest);
        out = result;
    }
    out
}

#[track_caller]
fn assert_same(ours: &str, three: &str, what: &str) {
    let (a, b) = (canonical(ours), canonical(three));
    assert!(
        a == b,
        "{what}: generated WGSL differs from three.js r188\n--- port\n{a}\n--- three\n{b}"
    );
}

#[track_caller]
fn assert_kernel(flow: &ComputeFlow, three: &str, dispatch: u32) {
    let name = flow.name.as_deref().expect("three-rs: a named kernel");
    let program = NodeBuilder::new().build_compute(flow);
    assert_same(&program.wgsl, three, name);
    assert_eq!(program.dispatch, [dispatch, 1, 1], "{name}");
}

/// The statements of `main`, one a line, without the declarations around them.
fn flow_lines(wgsl: &str) -> String {
    let wgsl = canonical(wgsl);
    let at = wgsl.find("\t// code\n").expect("three-rs: a main flow");
    wgsl[at..].to_string()
}

fn build(material: &MeshBasicNodeMaterial, context: &SetupContext) -> NodeProgram {
    NodeBuilder::new().build(&setup(material, context, None))
}

#[test]
fn particles_kernels_match_three() {
    let particles = particles::particles();
    // `ceil( 200000 / 64 )`.
    assert_kernel(
        &particles.compute_init,
        include_str!("fixtures/webgpu_compute_particles/init_particles.compute.wgsl"),
        3125,
    );
    assert_kernel(
        &particles.compute_particles,
        include_str!("fixtures/webgpu_compute_particles/update_particles.compute.wgsl"),
        3125,
    );
}

/// The sprite's fragment: the colour buffer read at the flat instance varying,
/// and `shapeCircle()`'s smooth edge under `alphaToCoverage`. Its vertex stage
/// is `webgpu_sprites`' with `positions.toAttribute()` for `positionLocal`.
#[test]
fn particles_sprite_matches_three() {
    let particles = particles::particles();
    let material = particles::material(&particles);
    let program =
        with_alpha_to_coverage_samples(true, || build(&material, &SetupContext::default()));
    assert_eq!(
        flow_lines(&program.fragment_wgsl),
        flow_lines(include_str!(
            "fixtures/webgpu_compute_particles/sprite.frag.wgsl"
        ))
    );
    // The attribute, the colour index and what they feed; the rest is the
    // sprite expansion `webgpu_sprites` already gates.
    for wgsl in [
        program.vertex_wgsl.as_str(),
        include_str!("fixtures/webgpu_compute_particles/sprite.vert.wgsl"),
    ] {
        assert!(
            wgsl.contains("\tpositionLocal = position;\n\tpositionLocal = nodeAttribute0;\n"),
            "{wgsl}"
        );
        assert!(wgsl.contains(" = instanceIndex;\n"), "{wgsl}");
    }
}
