//! The rung's first real gate: the WGSL the node system generates for
//! `webgpu_compute_points` against three.js r188's own dump of the same page.
//!
//! The graded image of this example is a 2x2 block of lit pixels on a black
//! 400x250 frame (the scout's finding): it passes at 0.0% whether the compute
//! stage works or does nothing at all. So the shader text is checked here, and
//! the simulation's arithmetic in `tests/renderer_compute_points.rs`.
//!
//! The dumps in `docs/rung12/` are three's, verbatim. [`canonical`] is the only
//! thing between them and the port's output, and every rule in it is a
//! divergence listed in `docs/nodes.md` §8:
//!
//! - the banner line;
//! - `enable subgroups;` and the `@builtin( subgroup_size )` parameter, which
//!   three emits for TSL subgroup functions this port does not have. `enable
//!   subgroups;` is not in the WGSL dialect wgpu implements, so keeping it
//!   would refuse to compile;
//! - three's `let nodeConstN` for a temp it caches, where the port assigns a
//!   `nodeVarN` or, for a conversion, repeats it ([`lets_as_vars`]);
//! - the *numbers* in `nodeUniformN` / `nodeVarN` / `nodeVaryingN`. Three's come from counters that have already been running
//!   for the whole page; the port's restart at 0 per build. Renumbering both
//!   sides by order of first appearance keeps the check on the thing that
//!   matters — that the same value is referred to in the same places.
//!
//! Nothing else is normalised. Whitespace, statement order, literal spelling
//! and the storage access modes are compared as they are.

use std::collections::HashMap;

use three_rs::materials::{setup, SetupContext};
use three_rs::nodes::{BindingDesc, NodeBuilder};

#[path = "../examples/webgpu_compute_points.rs"]
#[allow(dead_code)]
mod example;

/// Renumber `prefix<digits>` by order of first appearance, and apply the
/// banner / subgroup rules. See the module comment.
fn canonical(wgsl: &str) -> String {
    let mut out = wgsl.replace(
        "// Three.js r188 - Node System",
        "// three-rs - Node System",
    );
    out = out.replace("enable subgroups;\n", "");
    out = out.replace(
        ",\n\t@builtin( subgroup_size ) subgroupSize : u32 ) {",
        " ) {",
    );

    // Longest prefix first: `nodeVarying` must not be renumbered as `nodeVar`.
    for prefix in ["nodeUniform", "nodeVarying", "nodeVar"] {
        let mut seen: HashMap<String, usize> = HashMap::new();
        let mut result = String::with_capacity(out.len());
        let mut rest = out.as_str();
        while let Some(at) = rest.find(prefix) {
            result.push_str(&rest[..at]);
            let after = &rest[at + prefix.len()..];
            let digits: String = after.chars().take_while(char::is_ascii_digit).collect();
            if digits.is_empty() {
                result.push_str(prefix);
                rest = after;
                continue;
            }
            let next = seen.len();
            let n = *seen.entry(digits.clone()).or_insert(next);
            result.push_str(&format!("{prefix}{n}"));
            rest = &after[digits.len()..];
        }
        result.push_str(rest);
        out = result;
    }
    out
}

/// Three's `let`s the way the port writes the same temps: a conversion is
/// written out where it is read, anything else is assigned to a var.
fn lets_as_vars(three: &str) -> String {
    let mut out = String::new();
    let mut conversions: Vec<(&str, &str)> = Vec::new();
    for line in three.lines() {
        let mut line = line.to_string();
        if let Some((name, value)) = line
            .strip_prefix("\tlet ")
            .and_then(|rest| rest.strip_suffix(';'))
            .and_then(|rest| rest.split_once(" = "))
        {
            if value.starts_with("f32( ") {
                let at = three.find(&format!("let {name} = ")).expect("the let");
                let name = &three[at + 4..][..name.len()];
                let value = &three[at + 4 + name.len() + 3..][..value.len()];
                conversions.push((name, value));
                continue;
            }
            line = format!("\t{name} = {value};");
        }
        for (name, value) in &conversions {
            line = line.replace(name, value);
        }
        out.push_str(&line.replace("nodeConst", "nodeVar"));
        out.push('\n');
    }
    out
}

/// A `let` has no declaration among the `// vars`, and the empty block has a
/// blank line more.
fn without_var_declarations(wgsl: &str) -> String {
    wgsl.lines()
        .filter(|line| !line.is_empty() && !line.starts_with("var<private> nodeVar"))
        .map(|line| format!("{line}\n"))
        .collect()
}

#[track_caller]
fn assert_same(generated: &str, three: &str, what: &str) {
    let (a, b) = (canonical(generated), canonical(three));
    if a == b {
        return;
    }
    let mut report = String::new();
    for (i, (left, right)) in a.lines().zip(b.lines()).enumerate() {
        if left != right {
            report.push_str(&format!(
                "line {}:\n  port : {left:?}\n  three: {right:?}\n",
                i + 1
            ));
        }
    }
    if a.lines().count() != b.lines().count() {
        report.push_str(&format!(
            "line counts differ: port {} three {}\n",
            a.lines().count(),
            b.lines().count()
        ));
    }
    panic!("{what}: generated WGSL differs from three.js r188\n{report}");
}

/// `computeNode.onInit` — `precomputeShaderNode`.
#[test]
fn precompute_velocity_matches_three() {
    let particles = example::particles();
    let precompute = particles
        .update
        .on_init
        .as_ref()
        .expect("the update kernel carries the precompute as its onInit");
    let program = NodeBuilder::new().build_compute(precompute);
    assert_same(
        &without_var_declarations(&program.wgsl),
        &without_var_declarations(&lets_as_vars(include_str!(
            "../docs/rung12/precompute_velocity.compute.wgsl"
        ))),
        "precompute_velocity",
    );
    // `ceil( 300000 / 64 )`, three's own dispatch for this page.
    assert_eq!(program.dispatch, [4688, 1, 1]);
    assert_eq!(program.workgroup_size, [64, 1, 1]);
}

/// `computeNode` — `Points / Update`, the per-frame kernel.
#[test]
fn update_particles_matches_three() {
    let particles = example::particles();
    let program = NodeBuilder::new().build_compute(&particles.update);
    assert_same(
        &program.wgsl,
        include_str!("../docs/rung12/update_particles.compute.wgsl"),
        "update_particles",
    );
    assert_eq!(program.dispatch, [4688, 1, 1]);
}

/// The render half. Not a whole-file diff: `PointsNodeMaterial.vert.wgsl` and
/// `.frag.wgsl` differ from the port's output only by two divergences
/// that predate this rung and are already in `docs/nodes.md` §8 — three's
/// `VERTEX_` sub-build temps and the order the declarations come out in — plus
/// the binding-number divergence §8 gains here. `examples/dump_wgsl.rs` prints
/// both modules for the eyeball diff against the vendored dumps; what is
/// asserted here is what is *new*, and what would be a silently wrong frame:
///
/// - the storage buffer is `read`, not `read_write`, outside compute
///   (`WGSLNodeBuilder.getNodeAccess()`), and runtime-sized;
/// - one binding, visible to both stages, rather than three's two;
/// - `instanceIndex` reaches the fragment stage as a **flat** `u32` varying.
///   WGSL has no `instance_index` in a fragment entry point at all, so getting
///   this wrong does not compile; getting the `flat` wrong interpolates an
///   index and reads the wrong particle.
#[test]
fn points_material_reads_the_storage_buffer() {
    let material = example::material();
    let flow = setup(&material, &SetupContext::default(), None);
    let program = NodeBuilder::new().build(&flow);

    for (stage, wgsl) in [
        ("vertex", &program.vertex_wgsl),
        ("fragment", &program.fragment_wgsl),
    ] {
        assert!(
            wgsl.contains("\tvalue : array< vec2<f32> >\n"),
            "{stage}: the storage array is runtime-sized, with no element count"
        );
        assert!(
            wgsl.contains("var<storage, read> nodeUniform0 : nodeUniform0Struct;"),
            "{stage}: the storage buffer is read-only outside the compute stage"
        );
    }

    // `varyings.nodeVarying0 = instanceIndex;` in the vertex stage, read as a
    // flat parameter in the fragment stage.
    assert!(program
        .vertex_wgsl
        .contains("\tvaryings.nodeVarying0 = instanceIndex;\n"));
    assert!(program.fragment_wgsl.contains(
        "fn main( @location( 0 ) @interpolate(flat, either) nodeVarying0 : u32 ) -> OutputStruct {"
    ));
    assert!(
        program
            .fragment_wgsl
            .contains("nodeUniform0.value[ nodeVarying0 ]"),
        "the fragment stage indexes the buffer with the varying, not a builtin"
    );

    // One binding for the buffer, not three's two. Group 1 is the object group:
    // storage buffer at 0, the uniform struct at 1.
    let object_group = program.groups.last().expect("an object group");
    let buffers = object_group
        .iter()
        .filter(|desc| matches!(desc, BindingDesc::Buffer { .. }))
        .count();
    assert_eq!(buffers, 1, "one binding for one storage buffer");
    match &object_group[0] {
        BindingDesc::Buffer { visibility, .. } => {
            assert!(visibility.vertex && visibility.fragment && !visibility.compute);
        }
        other => panic!("expected the storage buffer at binding 0, got {other:?}"),
    }
}

#[test]
fn scalar_dispatch_spills_into_y_at_the_device_limit() {
    use three_rs::nodes::{compute_dispatch, ComputeFlow};

    let size = [8, 4, 2];
    for (count, grid) in [
        (0, [0, 1, 1]),
        (1, [1, 1, 1]),
        (64, [1, 1, 1]),
        (65, [2, 1, 1]),
        (7 * 64, [7, 1, 1]),
        (7 * 64 + 1, [7, 2, 1]),
        (14 * 64 + 1, [7, 3, 1]),
    ] {
        assert_eq!(compute_dispatch(count, size, 7), grid, "count = {count}");
    }
    let flow = ComputeFlow::new(vec![], 200 * 200 * 200);
    assert_eq!(
        NodeBuilder::new().build_compute(&flow).dispatch,
        [65_535, 2, 1]
    );
    assert_eq!(
        compute_dispatch(8_000_000, [64, 1, 1], 131_072),
        [125_000, 1, 1]
    );
}

/// `If( … )` and `select( … )` on a number build the condition as a `bool`,
/// as three's `ConditionalNode` does; an `f32` there is no WGSL.
#[test]
fn a_number_is_a_condition() {
    use three_rs::nodes::tsl::{float, if_then, instance_index, instanced_array, uniform_settable};
    use three_rs::nodes::{ComputeFlow, Type};

    let out = instanced_array(1, Type::F32);
    let element = || out.element(instance_index());
    let (flag, _) = uniform_settable(Type::F32, vec![1.0]);
    let kernel = ComputeFlow::kernel(vec![
        if_then(flag.clone(), vec![element().assign(1.0)]),
        element().assign(flag.select(float(2.0), element())),
        element().assign(flag.greater_than(0.5).select(float(3.0), element())),
    ]);
    let wgsl = NodeBuilder::new().build_compute(&kernel).wgsl;
    let conditions: Vec<&str> = wgsl
        .lines()
        .filter_map(|line| line.trim().strip_prefix("if ( "))
        .collect();
    assert_eq!(
        conditions,
        [
            "bool( object.nodeUniform0 ) ) {",
            "bool( object.nodeUniform0 ) ) {",
            "( object.nodeUniform0 > 0.5 ) ) {",
        ],
        "{wgsl}"
    );
}
