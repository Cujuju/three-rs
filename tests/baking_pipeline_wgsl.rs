//! `LightMapper`, `SeamStitchGenerator` and `GutterFillGenerator` against
//! three.js r188's own WGSL.
//!
//! `webgpu_baking_lightmap` runs the three of them behind a path tracer whose
//! BVH comes from a CDN. `tests/fixtures/baking_pipeline/` therefore comes from
//! `tools/dump-pages/baking_pipeline.html`, the page's room with an irradiance
//! that needs no BVH:
//!
//! ```sh
//! node tools/dump-webgpu.mjs baking_pipeline \
//!     --html tools/dump-pages/baking_pipeline.html
//! ```
//!
//! What is compared is the module from `// codes` on, with the numbers of the
//! generated names renumbered by order of first appearance and the locals
//! compared as a set, as in `tests/nodes_compute_reduce_wgsl.rs`.

use std::collections::HashMap;
use std::rc::Rc;

use three_rs::addons::utils::{GutterFillGenerator, SeamStitchGenerator};
use three_rs::geometries::sphere_geometry;
use three_rs::materials::{setup, SetupContext};
use three_rs::nodes::{ComputeFlow, NodeBuilder};
use three_rs::objects::Mesh;
use three_rs::{MeshBasicNodeMaterial, Texture};

macro_rules! three {
    ($name:literal) => {
        include_str!(concat!("fixtures/baking_pipeline/", $name, ".wgsl"))
    };
}

/// Identifiers whose spelling is a counter, as the prefix
/// they are renumbered under.
fn renamed(word: &str) -> Option<&'static str> {
    let numbered = |prefix: &str| {
        word.strip_prefix(prefix)
            .is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
    };
    ["nodeVar", "nodeConst", "nodeVarying", "nodeUniform"]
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
            .or_else(|| wgsl[at..].find("\n@vertex"))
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
fn check(flow: &ComputeFlow, three: &str, what: &str) {
    let program = NodeBuilder::new().build_compute(flow);
    assert_same(&program.wgsl, three, what);
}

#[track_caller]
fn check_fragment(material: &MeshBasicNodeMaterial, three: &str, what: &str) {
    let flow = setup(material, &SetupContext::default(), None);
    let program = NodeBuilder::new().build(&flow);
    assert_same(&program.fragment_wgsl, three, what);
}

#[track_caller]
fn check_vertex(material: &MeshBasicNodeMaterial, three: &str, what: &str) {
    let flow = setup(material, &SetupContext::default(), None);
    let program = NodeBuilder::new().build(&flow);
    assert_same(&program.vertex_wgsl, three, what);
}

/// A sphere, whose own `uv` has a seam from pole to pole.
#[test]
fn seam_stitch_matches_three() {
    let sphere = Mesh::new(
        Rc::new(sphere_geometry(1.0, 32, 16)),
        MeshBasicNodeMaterial::new(),
    );
    let mut generator = SeamStitchGenerator::new();
    generator.channel = 0;
    generator.set_geometry(&sphere);
    generator.prepare(&Texture::new(200, 200, None));
    let passes = generator.passes().expect("the sphere has a seam");
    for (flow, three, what) in [
        (passes[0], three!("seam_initialize.compute"), "initialize"),
        (passes[1], three!("seam_limit.compute"), "limit"),
        (passes[2], three!("seam_residual.compute"), "residual"),
        (passes[3], three!("seam_solve.compute"), "solve"),
    ] {
        check(flow, three, &format!("seam stitch {what}"));
    }
    check_fragment(
        generator.copy_material(),
        three!("seam_copy.fragment"),
        "seam copy",
    );
    let points = generator.points().expect("the sphere has a seam");
    let points = points.borrow();
    let material = points.material().expect("points have a material");
    check_vertex(material, three!("seam_points.vertex"), "seam points");
    check_fragment(material, three!("seam_points.fragment"), "seam points");
}

/// A 200 texel map: levels of 100, 50, 25, 12, 6, 3 and 1 texels. The first
/// push reads the map, the last pull too, the others the level above.
#[test]
fn gutter_fill_matches_three() {
    let mut generator = GutterFillGenerator::new();
    generator.prepare(&Texture::new(200, 200, None));
    let passes = generator.passes();
    let sizes: Vec<u32> = passes.iter().map(|(_, [x, _, _])| *x).collect();
    assert_eq!(sizes, [13, 7, 4, 2, 1, 1, 1, 1, 1, 2, 4, 7, 13]);
    for (i, (flow, _)) in passes.iter().enumerate() {
        let three = match i {
            0 => three!("gutter_push_map.compute"),
            1..=6 => three!("gutter_push.compute"),
            7..=11 => three!("gutter_pull.compute"),
            _ => three!("gutter_pull_map.compute"),
        };
        check(flow, three, &format!("gutter fill pass {i}"));
    }
    check_fragment(
        generator.fill_material(),
        three!("gutter_resolve.fragment"),
        "gutter resolve",
    );
}
