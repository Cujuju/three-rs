//! Every kernel and display mode of `webgpu_compute_reduce` against three.js
//! r188's own WGSL.
//!
//! The page runs one algorithm a side and shows one display mode; the rest are
//! behind its GUI. `tests/fixtures/compute_reduce/` therefore comes from
//! `tools/dump-pages/compute_reduce.html`, the page's own code running all of
//! them:
//!
//! ```sh
//! node tools/dump-webgpu.mjs compute_reduce \
//!     --html tools/dump-pages/compute_reduce.html
//! ```
//!
//! What is compared is the module from `// codes` on, plus the workgroup
//! arrays and the kernel's own declarations. [`canonical`] and [`code`] are
//! what stands between the two texts:
//!
//! - names. The page names its buffers with `setName()`, which the port has
//!   no equivalent of, and the numbers in the rest come from counters that
//!   differ. Each is renumbered by order of first appearance;
//! - the function's local declarations are compared as a set, because three
//!   lists them in the order its analyze stage met them;
//! - `@builtin( subgroup_size )`, which three declares in every kernel and the
//!   port in those that read it.

use std::collections::HashMap;

#[path = "../examples/webgpu_compute_reduce.rs"]
#[allow(dead_code)]
mod page;

use page::{Algorithm, DisplayMode, Side, SIZE};
use three_rs::materials::{setup, SetupContext};
use three_rs::nodes::{ComputeFlow, NodeBuilder};
use three_rs::MeshBasicNodeMaterial;

macro_rules! three {
    ($name:literal) => {
        include_str!(concat!("fixtures/compute_reduce/", $name, ".wgsl"))
    };
}

/// Identifiers whose spelling is a counter or a `setName()`, as the prefix
/// they are renumbered under.
fn renamed(word: &str) -> Option<&'static str> {
    let numbered = |prefix: &str| {
        word.strip_prefix(prefix)
            .is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
    };
    if word.starts_with("Current_")
        || word.starts_with("CurrentVectorized_")
        || word.starts_with("WorkgroupSums_")
        || numbered("nodeUniform")
    {
        return Some("uniform");
    }
    [
        "nodeVar",
        "nodeConst",
        "nodeVarying",
        "WorkgroupArray_",
        "fn",
    ]
    .into_iter()
    .find(|prefix| numbered(prefix))
}

fn canonical(wgsl: &str) -> String {
    let mut names: HashMap<String, String> = HashMap::new();
    let mut counts: HashMap<&str, usize> = HashMap::new();
    let mut out = String::with_capacity(wgsl.len());
    let mut rest = wgsl;
    let is_word = |c: char| c.is_ascii_alphanumeric() || c == '_';
    while !rest.is_empty() {
        let end = rest.find(|c| !is_word(c)).unwrap_or(rest.len());
        let (word, after) = rest.split_at(end);
        match renamed(word) {
            Some(prefix) => {
                let name = names.entry(word.to_string()).or_insert_with(|| {
                    let n = counts.entry(prefix).or_default();
                    *n += 1;
                    format!("{prefix}#{n}")
                });
                out.push_str(name);
            }
            None => out.push_str(word),
        }
        let next = after.find(is_word).unwrap_or(after.len());
        out.push_str(&after[..next]);
        rest = &after[next..];
    }
    out
}

/// The code of a module, and the types its main function's locals have.
fn code(wgsl: &str) -> (String, Vec<String>) {
    let mut wgsl = wgsl.to_string();
    if wgsl.matches("subgroupSize").count() == 1 {
        wgsl = wgsl.replace(",\n\t@builtin( subgroup_size ) subgroupSize : u32", "");
    }
    let at = wgsl.find("// codes").expect("a module has codes");
    let mut text = String::new();
    for line in wgsl.lines().filter(|l| l.starts_with("var<workgroup>")) {
        text.push_str(line);
        text.push('\n');
    }
    let (functions, main) = wgsl[at..].split_at(
        wgsl[at..]
            .find("\n@compute")
            .or_else(|| wgsl[at..].find("\n@fragment"))
            .expect("an entry point"),
    );
    for line in functions.lines().filter(|l| !l.trim().is_empty()) {
        text.push_str(line);
        text.push('\n');
    }

    // `var name : type;` at the head of the function, against the `var name :
    // type = value;` that stays where it is.
    let is_local = |l: &&str| l.starts_with("\tvar ") && l.ends_with(';') && !l.contains('=');
    let mut locals: Vec<String> = main
        .lines()
        .filter(is_local)
        .map(|l| {
            let (name, ty) = l.split_once(" : ").expect("a typed local");
            let name = name.trim_start_matches("\tvar ");
            format!("{} : {ty}", renamed(name).unwrap_or(name))
        })
        .collect();
    locals.sort();
    for line in main
        .lines()
        .filter(|l| !is_local(l) && !l.trim().is_empty())
    {
        text.push_str(line);
        text.push('\n');
    }
    (canonical(&text), locals)
}

#[track_caller]
fn assert_same(port: &str, three: &str, what: &str) {
    let ((a, locals_a), (b, locals_b)) = (code(port), code(three));
    let mut report = String::new();
    let (left, right): (Vec<_>, Vec<_>) = (a.lines().collect(), b.lines().collect());
    for i in 0..left.len().max(right.len()) {
        if left.get(i) != right.get(i) {
            report.push_str(&format!(
                "line {}:\n  port : {:?}\n  three: {:?}\n",
                i + 1,
                left.get(i),
                right.get(i)
            ));
        }
    }
    if locals_a != locals_b {
        report.push_str(&format!(
            "locals:\n  port : {locals_a:?}\n  three: {locals_b:?}\n"
        ));
    }
    assert!(
        report.is_empty(),
        "{what}: generated WGSL differs from three.js r188\n{report}\n{port}"
    );
}

fn side() -> Side {
    Side::new(&vec![1; SIZE as usize], true, Algorithm::Reduce0)
}

#[track_caller]
fn check(flow: &ComputeFlow, three: &str, dispatch: u32, what: &str) {
    let program = NodeBuilder::new().build_compute(flow);
    assert_same(&program.wgsl, three, what);
    assert_eq!(program.dispatch, [dispatch, 1, 1], "{what}");
}

#[test]
fn reset_and_baseline_match_three() {
    let side = side();
    check(
        &side.compute_reset_buffer,
        three!("reset_buffer.compute"),
        SIZE / 64,
        "reset_buffer",
    );
    let calls = side.create_calls(Algorithm::IncorrectBaseline);
    check(&calls[0], three!("baseline.compute"), SIZE / 64, "baseline");
}

/// Eighteen dispatches of one kernel, `size / 2` invocations down to 1.
#[test]
fn reduce_0_matches_three() {
    let calls = side().create_calls(Algorithm::Reduce0);
    assert_eq!(calls.len(), 18);
    for (i, call) in calls.iter().enumerate() {
        let count = SIZE >> (i + 1);
        assert_eq!(call.count, Some(count as usize));
        check(
            call,
            three!("reduce_0.compute"),
            count.div_ceil(256),
            "reduce_0",
        );
    }
}

/// `Loop( condition )`: a `while`.
#[test]
fn reduce_1_matches_three() {
    let calls = side().create_calls(Algorithm::Reduce1);
    let [accumulate, block, last] = &calls[..] else {
        panic!("three kernels");
    };
    check(
        accumulate,
        three!("reduce_1_accumulate.compute"),
        256,
        "accumulate",
    );
    check(block, three!("reduce_1_block.compute"), 1, "block");
    check(last, three!("reduce_1_final.compute"), 1, "final");
}

#[test]
fn reduce_2_matches_three() {
    let calls = side().create_calls(Algorithm::Reduce2);
    let [accumulate, block] = &calls[..] else {
        panic!("two kernels");
    };
    check(
        accumulate,
        three!("reduce_2_accumulate.compute"),
        256,
        "accumulate",
    );
    check(block, three!("reduce_2_block.compute"), 1, "block");
}

#[test]
fn reduce_3_matches_three() {
    let calls = side().create_calls(Algorithm::Reduce3);
    let [rows, sums] = &calls[..] else {
        panic!("two kernels");
    };
    check(rows, three!("reduce_3.compute"), 128, "rows");
    check(sums, three!("reduce_workgroup_sums.compute"), 1, "sums");
}

/// `Loop( { …, update: '<<= subgroupSizeLog' } )`: the update as text.
#[test]
fn reduce_4_matches_three() {
    let calls = side().create_calls(Algorithm::Reduce4);
    let [vectors, sums] = &calls[..] else {
        panic!("two kernels");
    };
    check(vectors, three!("reduce_4.compute"), 64, "vectors");
    check(sums, three!("reduce_workgroup_sums.compute"), 1, "sums");
}

#[test]
fn display_modes_match_three() {
    let side = side();
    for (mode, three) in [
        (DisplayMode::InputGrid, three!("input_grid.fragment")),
        (DisplayMode::InputLog2, three!("input_log2.fragment")),
        (
            DisplayMode::InputElement0,
            three!("input_element_0.fragment"),
        ),
        (
            DisplayMode::WorkgroupSumGrid,
            three!("workgroup_sum_grid.fragment"),
        ),
    ] {
        let mut material = MeshBasicNodeMaterial::new();
        material.color_node = Some(side.display_node(mode));
        let flow = setup(&material, &SetupContext::default(), None);
        let program = NodeBuilder::new().build(&flow);
        assert_same(&program.fragment_wgsl, three, &format!("{mode:?}"));
    }
}
