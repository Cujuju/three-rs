//! Every kernel of the `PrefixSum` addon and of `webgpu_compute_prefix_sum`,
//! and the page's plane, against three.js r188's own WGSL.
//!
//! The page runs three of the addon's five kernels, over `u32`s and exclusive.
//! `tests/fixtures/compute_prefix_sum/` therefore comes from
//! `tools/dump-pages/compute_prefix_sum.html`, the page's own code followed by
//! the kernels it does not reach and by all five for 4096 `f32`s and `i32`s,
//! inclusive:
//!
//! ```sh
//! node tools/dump-webgpu.mjs compute_prefix_sum \
//!     --html tools/dump-pages/compute_prefix_sum.html
//! ```
//!
//! What is compared is the module from `// codes` on, plus the workgroup
//! arrays and the kernel's own declarations. [`canonical`] and [`code`] are
//! what stands between the two texts:
//!
//! - the numbers in generated names come from counters that differ. Each is
//!   renumbered by order of first appearance. The buffers' names are the
//!   addon's own, and are compared;
//! - the function's local declarations are compared as a set, because three
//!   lists them in the order its analyze stage met them. So are the functions
//!   of the plane: a call's arguments come before its function in three and
//!   after it here;
//! - `@builtin( subgroup_size )`, which three declares in every kernel and the
//!   port in those that read it.
//!
//! The one constant that is meant to differ is in
//! [`the_exclusive_sum_matches_three`].
use std::collections::HashMap;

#[path = "../examples/webgpu_compute_prefix_sum.rs"]
#[allow(dead_code)]
mod page;

use page::SIZE;
use three_rs::addons::gpgpu::{PrefixSum, PrefixSumOptions};
use three_rs::materials::{setup, SetupContext};
use three_rs::nodes::tsl::instanced_array;
use three_rs::nodes::{ComputeFlow, NodeBuilder, Type};

macro_rules! three {
    ($name:literal) => {
        include_str!(concat!("fixtures/compute_prefix_sum/", $name, ".wgsl"))
    };
}

/// Identifiers whose spelling is a counter, as the prefix they are renumbered
/// under.
fn renamed(word: &str) -> Option<&'static str> {
    [
        "nodeUniform",
        "nodeVar",
        "nodeConst",
        "nodeVarying",
        "WorkgroupArray_",
        "fn",
    ]
    .into_iter()
    .find(|prefix| {
        word.strip_prefix(prefix)
            .is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
    })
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
    // `fn fnN ( parameters`, up to the next one, in order of the parameters.
    let mut functions: Vec<&str> = functions.split("\nfn ").skip(1).collect();
    functions.sort_by_key(|f| f.split_once('(').expect("parameters").1);
    for function in functions {
        text.push_str("fn ");
        for line in function.lines().filter(|l| !l.trim().is_empty()) {
            text.push_str(line);
            text.push('\n');
        }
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

#[track_caller]
fn check(flow: &ComputeFlow, three: &str, dispatch: u32, what: &str) {
    let program = NodeBuilder::new().build_compute(flow);
    assert_same(&program.wgsl, three, what);
    assert_eq!(program.dispatch, [dispatch, 1, 1], "{what}");
}

/// The page's own sum. Three's guard on the last write lets through the one it
/// is there to stop; see `PrefixSum`'s downsweep.
#[test]
fn the_exclusive_sum_matches_three() {
    let sum = page::page().prefix_sum;
    let downsweep = three!("u32_exclusive_downsweep.compute");
    let guard = |limit: u32| format!("< {limit}u )");
    assert_eq!(downsweep.matches(&guard(SIZE - 1)).count(), 2);
    let downsweep = downsweep.replace(&guard(SIZE - 1), &guard(SIZE - 3));

    let kernels = sum.kernels();
    let [single_thread, reduce, _, long, sweep] = kernels[..] else {
        panic!("five kernels");
    };
    let single = three!("u32_exclusive_single_thread.compute");
    check(single_thread, single, 1, "single thread");
    check(reduce, three!("u32_exclusive_reduce.compute"), 16, "reduce");
    let spine = three!("u32_exclusive_spine_scan_long.compute");
    check(long, spine, 1, "spine scan long");
    check(sweep, &downsweep, 16, "downsweep");
}

#[test]
fn the_inclusive_sums_match_three() {
    let f32s = [
        (
            "Single Thread",
            three!("f32_inclusive_single_thread.compute"),
        ),
        ("Reduce", three!("f32_inclusive_reduce.compute")),
        (
            "Spine Scan Short",
            three!("f32_inclusive_spine_scan_short.compute"),
        ),
        (
            "Spine Scan Long",
            three!("f32_inclusive_spine_scan_long.compute"),
        ),
        ("Downsweep", three!("f32_inclusive_downsweep.compute")),
    ];
    let i32s = [
        (
            "Single Thread",
            three!("i32_inclusive_single_thread.compute"),
        ),
        ("Reduce", three!("i32_inclusive_reduce.compute")),
        (
            "Spine Scan Short",
            three!("i32_inclusive_spine_scan_short.compute"),
        ),
        (
            "Spine Scan Long",
            three!("i32_inclusive_spine_scan_long.compute"),
        ),
        ("Downsweep", three!("i32_inclusive_downsweep.compute")),
    ];
    for (ty, three) in [(Type::F32, f32s), (Type::I32, i32s)] {
        let sum = PrefixSum::new(&instanced_array(4096, ty), PrefixSumOptions::default());
        let kernels = sum.kernels();
        assert_eq!(kernels.len(), three.len());
        for ((kernel, (name, three)), dispatch) in kernels.iter().zip(three).zip([1, 4, 1, 1, 4]) {
            assert_eq!(kernel.name, Some(format!("Prefix Sum / {name}")));
            check(kernel, three, dispatch, &format!("{ty:?} {name}"));
        }
    }
}

#[test]
fn the_page_matches_three() {
    let page = page::page();
    let reset = three!("reset.compute");
    check(&page.compute_reset, reset, SIZE / 64, "reset");

    let plane = page.plane.borrow();
    let material = plane.mesh().and_then(|mesh| mesh.material.as_ref());
    let flow = setup(
        material.expect("a material"),
        &SetupContext::default(),
        None,
    );
    let fragment = NodeBuilder::new().build(&flow).fragment_wgsl;
    assert_same(&fragment, three!("display.fragment"), "display");
}
