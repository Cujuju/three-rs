//! `webgpu_vxgi`'s compute kernels and VXGI quad against three.js r188's own
//! dump of the page.
//!
//! The page is graded, but its image is one frame of one configuration. The
//! text of each shader is compared here: every kernel the page dispatches, in
//! dispatch order, and the cone gather the quad draws.
//!
//! The fixtures in `tests/fixtures/webgpu_vxgi` are `tools/dump-webgpu.mjs`'s
//! output, verbatim. [`canonical`] is all that stands between them and the
//! port: the banner, the subgroup directive and builtin wgpu does not have,
//! blank lines, the numbers in generated names, which three counts across the
//! page and the port per build, and, inside a helper function only, a `let`
//! three declares where the port assigns a var. Statement order, literals, access modes
//! and bindings are compared as they are.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use three_rs::addons::vxgi::{vxgi, VxgiVolume};
use three_rs::materials::{setup, SetupContext};
use three_rs::nodes::tsl::{sample, texture_uv, unpack_rgb_to_normal};
use three_rs::nodes::NodeBuilder;
use three_rs::textures::{DepthTexture, Texture};
use three_rs::{PerspectiveCamera, Scene};

#[path = "../examples/webgpu_vxgi.rs"]
#[allow(dead_code)]
mod example;

/// `text` with the number after each `prefixes[i]` replaced by its order of
/// first appearance, and the prefix by `name`.
fn renumber(text: &str, prefixes: &[&str], name: &str) -> String {
    let mut seen: HashMap<String, usize> = HashMap::new();
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some((at, prefix)) = prefixes
        .iter()
        .filter_map(|prefix| rest.find(prefix).map(|at| (at, *prefix)))
        .min()
    {
        out.push_str(&rest[..at]);
        rest = &rest[at + prefix.len()..];
        let digits = rest.chars().take_while(char::is_ascii_digit).count();
        if digits == 0 {
            out.push_str(prefix);
            continue;
        }
        let next = seen.len();
        let key = format!("{prefix}{}", &rest[..digits]);
        let n = *seen.entry(key).or_insert(next);
        out.push_str(&format!("{name}{n}"));
        rest = &rest[digits..];
    }
    out.push_str(rest);
    out
}

/// `let nodeConst0` in one block and again in the next, as two names, without
/// the `let`.
fn distinct_lets(function: &str) -> String {
    let mut out = String::new();
    let mut names: HashMap<String, String> = HashMap::new();
    for (i, line) in function.lines().enumerate() {
        let mut line = line.to_owned();
        let declaration = line.clone();
        if let Some((name, value)) = declaration
            .trim_start()
            .strip_prefix("let ")
            .and_then(|rest| rest.split_once(" = "))
        {
            let fresh = format!("nodeLet{i}");
            line = format!("{fresh} = {}", value);
            for (old, new) in &names {
                line = line.replace(old.as_str(), new);
            }
            names.insert(name.to_owned(), fresh);
        } else {
            for (old, new) in &names {
                line = line.replace(old.as_str(), new);
            }
        }
        out.push_str(line.trim_start());
        out.push('\n');
    }
    out
}

/// See the module comment.
fn canonical(wgsl: &str) -> String {
    let mut text = wgsl
        .replace(
            "// Three.js r188 - Node System",
            "// three-rs - Node System",
        )
        .replace("enable subgroups;\n", "")
        .replace(
            ",\n\t@builtin( subgroup_size ) subgroupSize : u32 ) {",
            " ) {",
        );
    for prefix in ["nodeUniform", "nodeVarying", "fn"] {
        text = renumber(&text, &[prefix], prefix);
    }

    // Vars and consts are local, so each function counts its own.
    let mut out = String::new();
    for (i, function) in text.split("\nfn ").enumerate() {
        let function = if i == 0 {
            function.to_owned()
        } else {
            format!("\nfn {function}")
        };
        if i == 0 || function.starts_with("\nfn main(") {
            let function = renumber(&function, &["nodeVar"], "nodeVar");
            out.push_str(&renumber(&function, &["nodeConst"], "nodeConst"));
        } else {
            // A helper with a layout: the port assigns a var where three has
            // a `let` (`docs/nodes.md` §98), so both are one kind of temp.
            let function = distinct_lets(&function)
                .lines()
                .filter(|line| !line.starts_with("var nodeVar"))
                .map(|line| format!("{line}\n"))
                .collect::<String>();
            out.push_str(&renumber(&function, &["nodeVar", "nodeLet"], "temp"));
        }
    }
    out.lines()
        .map(str::trim_end)
        .filter(|line| !line.is_empty())
        .map(|line| format!("{line}\n"))
        .collect()
}

#[track_caller]
fn assert_same(generated: &str, three: &str, what: &str) {
    let (port, three) = (canonical(generated), canonical(three));
    if port == three {
        return;
    }
    let mut report = String::new();
    for (i, (left, right)) in port.lines().zip(three.lines()).enumerate() {
        if left != right {
            report.push_str(&format!(
                "line {}:\n  port : {left}\n  three: {right}\n",
                i + 1
            ));
        }
    }
    panic!(
        "{what}: generated WGSL differs from three.js r188 ({} lines against {})\n{report}",
        port.lines().count(),
        three.lines().count()
    );
}

/// The page's Cornell box, with the cube depth texture its point light's
/// shadow would have once drawn: the inject kernel is specialized for it.
fn cornell_box() -> Scene {
    let scene = Scene::new();
    example::add_cornell_box(&scene);
    scene.node.traverse(&mut |object| {
        if let Some(shadow) = object
            .borrow_mut()
            .light_mut()
            .and_then(|light| light.shadow.as_mut())
        {
            shadow.point_depth_texture();
        }
    });
    scene
}

macro_rules! fixture {
    ($name:literal) => {
        include_str!(concat!("fixtures/webgpu_vxgi/", $name))
    };
}

/// `VXGIVolume._voxelize()`, then `_light()`: what one `update()` dispatches.
#[test]
fn every_kernel_matches_three() {
    let radiance_mips = [
        (
            "VXGI / Radiance / Mip 1",
            fixture!("m12_compute_compute_VXGI_Radiance_Mip_1.wgsl"),
        ),
        (
            "VXGI / Radiance / Mip 2",
            fixture!("m13_compute_compute_VXGI_Radiance_Mip_2.wgsl"),
        ),
        (
            "VXGI / Radiance / Mip 3",
            fixture!("m14_compute_compute_VXGI_Radiance_Mip_3.wgsl"),
        ),
    ];
    let mut expected = vec![
        (
            "VXGI / Clear",
            fixture!("m05_compute_compute_VXGI_Clear.wgsl"),
        ),
        (
            "VXGI / Voxelize",
            fixture!("m06_compute_compute_VXGI_Voxelize.wgsl"),
        ),
        (
            "VXGI / Resolve",
            fixture!("m07_compute_compute_VXGI_Resolve.wgsl"),
        ),
        (
            "VXGI / Opacity / Mip 1",
            fixture!("m08_compute_compute_VXGI_Opacity_Mip_1.wgsl"),
        ),
        (
            "VXGI / Opacity / Mip 2",
            fixture!("m09_compute_compute_VXGI_Opacity_Mip_2.wgsl"),
        ),
        (
            "VXGI / Opacity / Mip 3",
            fixture!("m10_compute_compute_VXGI_Opacity_Mip_3.wgsl"),
        ),
        (
            "VXGI / Inject",
            fixture!("m11_compute_compute_VXGI_Inject.wgsl"),
        ),
    ];
    expected.extend(radiance_mips);
    expected.push((
        "VXGI / Bounce",
        fixture!("m15_compute_compute_VXGI_Bounce.wgsl"),
    ));
    // The bounce's mips are the same three programs, dispatched again.
    expected.extend(radiance_mips);

    let scene = cornell_box();
    let mut volume = VxgiVolume::new(example::RESOLUTION);
    let kernels = volume.kernels(&scene, true);

    let names: Vec<_> = kernels.iter().map(|flow| flow.name.as_deref()).collect();
    let expected_names: Vec<_> = expected.iter().map(|(name, _)| Some(*name)).collect();
    assert_eq!(names, expected_names);

    for (flow, (name, three)) in kernels.into_iter().zip(expected) {
        let program = NodeBuilder::new().build_compute(flow);
        assert_same(&program.wgsl, three, name);
    }
}

/// The part of a fragment's `main` from the cones' tangent frame on.
fn gather(wgsl: &str) -> &str {
    let at = wgsl.find("normalize( cross( ").expect("the tangent frame");
    &wgsl[wgsl[..at].rfind('\n').unwrap()..]
}

/// `VXGINode.setup()`: the jittered cones, the ambient occlusion march, the
/// debug raymarch and the two outputs.
///
/// The G-buffer decode ahead of them is not compared as text: three copies
/// the depth and the view position into a var each before the `const`, and
/// writes the dithered fragment coordinate out twice where the port shares
/// it. The page's rung covers it.
#[test]
fn the_cone_gather_matches_three() {
    let scene = Rc::new(RefCell::new(cornell_box()));
    let camera = Rc::new(RefCell::new(PerspectiveCamera::new(40.0, 1.6, 0.1, 100.0)));
    // The pre-pass's depth, and the normals it packs into `output`.
    let depth = DepthTexture::new();
    let normal = Texture::new(1, 1, None);
    let normal = sample(move |uv| unpack_rgb_to_normal(texture_uv(&normal, uv)));

    let vxgi = vxgi(
        &depth,
        Some(&normal),
        scene.clone(),
        camera,
        example::RESOLUTION,
    );
    vxgi.volume_mut().kernels(&scene.borrow(), true);
    let material = vxgi.quad_material();
    let program = NodeBuilder::new().build(&setup(&material, &SetupContext::default(), None));
    assert_same(
        gather(&program.fragment_wgsl),
        gather(fixture!("m17_fragment_fragment_VXGI.wgsl")),
        "VXGI",
    );
}
