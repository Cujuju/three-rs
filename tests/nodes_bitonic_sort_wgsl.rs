//! Every kernel of the `BitonicSort` addon and of
//! `webgpu_compute_sort_bitonic`, and the page's two planes, against three.js
//! r188's own WGSL.
//!
//! The page reaches its resets only after its timers have run a whole sort, and
//! never needs the addon's copy. `tests/fixtures/compute_sort_bitonic/`
//! therefore comes from `tools/dump-pages/compute_sort_bitonic.html`, the
//! page's own code running a whole cycle and one shorter sort:
//!
//! ```sh
//! node tools/dump-webgpu.mjs compute_sort_bitonic \
//!     --html tools/dump-pages/compute_sort_bitonic.html
//! ```
//!
//! What is compared is the module from `// codes` on, plus the workgroup
//! arrays and the kernel's own declarations. [`canonical`] and [`code`] are
//! what stands between the two texts:
//!
//! - the numbers in generated names come from counters that differ. Each is
//!   renumbered by order of first appearance. The buffers' names are the
//!   page's and the addon's own, and are compared;
//! - the function's local declarations are compared as a set, because three
//!   lists them in the order its analyze stage met them;
//! - `@builtin( subgroup_size )`, which three declares in every kernel and the
//!   port in those that read it.

use std::collections::HashMap;

#[path = "../examples/webgpu_compute_sort_bitonic.rs"]
#[allow(dead_code)]
mod page;

use page::{Side, Sorter, SIZE};
use three_rs::addons::gpgpu::BitonicSort;
use three_rs::materials::{setup, SetupContext};
use three_rs::nodes::tsl::instanced_array;
use three_rs::nodes::{ComputeFlow, NodeBuilder, Type};

macro_rules! three {
    ($name:literal) => {
        include_str!(concat!("fixtures/compute_sort_bitonic/", $name, ".wgsl"))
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

#[track_caller]
fn check(flow: &ComputeFlow, three: &str, dispatch: u32, what: &str) {
    let program = NodeBuilder::new().build_compute(flow);
    assert_same(&program.wgsl, three, what);
    assert_eq!(program.dispatch, [dispatch, 1, 1], "{what}");
}

/// The addon's ten kernels.
#[test]
fn the_addon_matches_three() {
    let data = instanced_array(SIZE as usize, Type::U32).set_name("Elements");
    let sort = BitonicSort::new(&data, 64);
    let three = [
        ("Local Sort", three!("local_sort.compute"), SIZE / 128),
        (
            "Global Flip",
            three!("global_flip_data.compute"),
            SIZE / 128,
        ),
        (
            "Global Flip",
            three!("global_flip_temp.compute"),
            SIZE / 128,
        ),
        (
            "Global Disperse",
            three!("global_disperse_data.compute"),
            SIZE / 128,
        ),
        (
            "Global Disperse",
            three!("global_disperse_temp.compute"),
            SIZE / 128,
        ),
        (
            "Local Disperse",
            three!("local_disperse_data.compute"),
            SIZE / 128,
        ),
        (
            "Local Disperse",
            three!("local_disperse_temp.compute"),
            SIZE / 128,
        ),
        ("Advance Step", three!("advance_step.compute"), 1),
        ("Copy Result", three!("copy_result.compute"), SIZE / 64),
        ("Reset", three!("reset.compute"), 1),
    ];
    let kernels = sort.kernels();
    assert_eq!(kernels.len(), three.len());
    for (kernel, (name, three, dispatch)) in kernels.iter().zip(three) {
        assert_eq!(kernel.name, Some(format!("Bitonic Sort / {name}")));
        check(kernel, three, dispatch, name);
    }
}

#[test]
fn the_pages_own_kernels_match_three() {
    let [left, right] = page::sides().0;
    check(
        &left.compute_init,
        three!("left_initialize.compute"),
        SIZE / 64,
        "left init",
    );
    check(
        &left.compute_reset_buffers,
        three!("left_reset_buffers.compute"),
        SIZE / 64,
        "left reset",
    );
    check(
        &right.compute_init,
        three!("right_initialize.compute"),
        SIZE / 64,
        "right init",
    );
    check(
        &right.compute_reset_buffers,
        three!("right_reset_buffers.compute"),
        SIZE / 64,
        "right reset",
    );

    let Sorter::GlobalSwapOnly(swaps) = &right.sorter else {
        panic!("the right side swaps globally");
    };
    check(
        &swaps.compute_bitonic_step,
        three!("right_compare_and_swap.compute"),
        SIZE / 128,
        "compare and swap",
    );
    check(
        &swaps.compute_align_current,
        three!("right_copy_buffer.compute"),
        SIZE / 64,
        "copy buffer",
    );
    check(
        &swaps.compute_set_algo,
        three!("right_advance_step.compute"),
        1,
        "advance step",
    );
    check(
        &swaps.compute_reset_algo,
        three!("right_reset_step.compute"),
        1,
        "reset step",
    );
}

#[test]
fn the_planes_match_three() {
    let fragment = |side: &Side| {
        let plane = side.plane.borrow();
        let material = plane.mesh().and_then(|mesh| mesh.material.as_ref());
        let flow = setup(
            material.expect("a material"),
            &SetupContext::default(),
            None,
        );
        NodeBuilder::new().build(&flow).fragment_wgsl
    };
    let [left, right] = page::sides().0;
    assert_same(&fragment(&left), three!("left_display.fragment"), "left");
    assert_same(&fragment(&right), three!("right_display.fragment"), "right");
}
