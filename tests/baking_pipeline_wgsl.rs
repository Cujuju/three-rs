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

use three_rs::addons::lighting::{LightMapper, LightMapperOptions};
use three_rs::addons::utils::{GutterFillGenerator, SeamStitchGenerator};
use three_rs::geometries::sphere_geometry;
use three_rs::lights::{DirectionalLight, LightKind, PointLight};
use three_rs::materials::phong::LightDesc;
use three_rs::materials::{setup, SetupContext};
use three_rs::nodes::tsl::{float, fract, to_var, vec3, vec3_join};
use three_rs::nodes::{ComputeFlow, NodeBuilder, NodeRef};
use three_rs::objects::Mesh;
use three_rs::{Color, MeshBasicNodeMaterial, Texture};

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

/// Two spellings of the port's vertex stage, as three has them. `flipY()` is
/// `( 1.0 - v.y )` in the port and bare in three (`NodeRef::flip_y`). A varying
/// that the vertex stage reads before the fragment stage has asked for it is
/// computed twice in the port, into a private and into the varying
/// (`Node::Varying` in `src/nodes/builder.rs`).
fn as_three_spells(vertex: &str) -> String {
    const VARYING: &str = "v_normalViewGeometry";
    let twice = vertex.contains(&format!("\tvaryings.{VARYING} = "));
    let mut wgsl = String::new();
    for line in vertex.lines() {
        let value = |line: &str| line.split_once(" = ").map(|(_, value)| value.to_string());
        if twice && line.starts_with(&format!("\t{VARYING} = ")) {
            let again = vertex
                .lines()
                .find(|l| l.starts_with(&format!("\tvaryings.{VARYING} = ")))
                .and_then(value);
            assert_eq!(value(line), again, "the same value twice");
            wgsl.push_str(&line.replacen(VARYING, &format!("varyings.{VARYING}"), 1));
        } else if twice && line.starts_with(&format!("\tvaryings.{VARYING} = ")) {
            continue;
        } else if twice {
            wgsl.push_str(&line.replace(
                &format!("( {VARYING} )"),
                &format!("( varyings.{VARYING} )"),
            ));
        } else {
            wgsl.push_str(line);
        }
        wgsl.push('\n');
    }
    let Some(at) = wgsl.find("( 1.0 - nodeVar") else {
        return wgsl;
    };
    let end = at + wgsl[at..].find(".y )").expect("the flipped component");
    format!(
        "{}{}{}",
        &wgsl[..at],
        &wgsl[at + 2..end + 2],
        &wgsl[end + 4..]
    )
}

#[track_caller]
fn check_vertex(material: &MeshBasicNodeMaterial, three: &str, what: &str) {
    let flow = setup(material, &SetupContext::default(), None);
    let program = NodeBuilder::new().build(&flow);
    assert_same(&as_three_spells(&program.vertex_wgsl), three, what);
}

/// A fragment module up to the naming classes of `docs/nodes.md` §8: what three
/// caches with `let nodeConstN` is a `nodeVarN` in the port, also in a
/// function's body, a function has another number, and the varyings are listed
/// in the order the two builders come upon them.
fn up_to_temporaries(wgsl: &str) -> String {
    // A `let` is a name of its own from there on: two blocks can have one of
    // the same number.
    let mut wgsl = wgsl.to_string();
    let mut constants = 1000;
    while let Some(at) = wgsl.find("let nodeConst") {
        let name = wgsl[at + 4..].split(' ').next().unwrap().to_string();
        let block = wgsl[at..]
            .find("\n\t}")
            .filter(|_| wgsl[..at].ends_with("\n\t\t"));
        let end = block.map_or(wgsl.len(), |length| at + length);
        let temporary = format!("nodeVar{constants}");
        let renamed: String = wgsl[at + 4..end]
            .split_inclusive(|c: char| !c.is_ascii_alphanumeric())
            .map(|word| match word.strip_prefix(&name) {
                Some(rest) if rest.len() <= 1 && !rest.starts_with(char::is_numeric) => {
                    format!("{temporary}{rest}")
                }
                _ => word.to_string(),
            })
            .collect();
        wgsl = format!("{}{renamed}{}", &wgsl[..at], &wgsl[end..]);
        constants += 1;
    }
    let (text, _) = code(&wgsl);
    let mut varyings = Vec::new();
    let mut lines = Vec::new();
    for line in text.lines() {
        // Every parameter of `main` is on a line of its own.
        if let Some((_, varying)) = line.split_once("@location( ") {
            let (_, varying) = varying.split_once(" ) ").expect("a location");
            let end = varying.find("f32").expect("floats");
            let end = end + varying[end..].find([',', ' ']).expect("more follows");
            varyings.push(varying[..end].to_string());
            lines.push(varying[end..].trim_start_matches(',').to_string());
        } else if !(line.starts_with("\tvar nodeVar") && line.ends_with(" : f32;")) {
            lines.push(line.to_string());
        }
    }
    lines.retain(|line| !line.is_empty());
    let mut text = lines.join("\n");
    if let Some(at) = text.find("fn fn") {
        let name = text[at + 3..].split(' ').next().unwrap().to_string();
        text = text.replace(&name, "function");
    }
    // Numbered once more, now that both sides have the same names, and a
    // function apart from `main`: the numbers of the port start again there.
    let text = text.replace('#', "");
    let (functions, main) = text.split_once("@fragment").expect("a fragment stage");
    let text = canonical(functions) + &canonical(main);
    let mut varyings: Vec<_> = varyings.iter().map(|v| v.replace('#', "")).collect();
    varyings.sort();
    format!("{}\n{text}", varyings.join("\n"))
}

#[track_caller]
fn assert_same_computation(port: &str, three: &str, what: &str) {
    let (a, b) = (up_to_temporaries(port), up_to_temporaries(three));
    assert_eq!(a, b, "{what}: generated WGSL differs from three.js r188");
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

/// The dump page's `irradiance()`.
fn irradiance(position: NodeRef, normal: NodeRef, sample: NodeRef) -> NodeRef {
    let to_light = to_var(None, vec3(0.0, 4.5, 0.0).sub(position.clone()));
    let lambert = to_light.normalize().dot(normal).max(0.0);
    let direct = lambert
        .mul(24.0)
        .div(to_light.dot(to_light.clone()).add(1.0));
    let tint = vec3_join(vec![
        position.x().mul(-0.1).add(0.4),
        float(0.4),
        position.x().mul(0.1).add(0.4),
    ]);
    tint.add(direct).mul(fract(sample.mul(0.618)).add(0.5))
}

#[test]
fn light_mapper_matches_three() {
    let options = LightMapperOptions {
        variance: true,
        guides: true,
        ..Default::default()
    };
    let mapper = LightMapper::with_float_sums(true, 200, irradiance, options).unwrap();
    let materials = mapper.materials();
    let [front, back] = materials.guides.expect("the guides are on");
    check_vertex(materials.front, three!("light_mapper.vertex"), "bake");
    check_vertex(front, three!("light_mapper_guides.vertex"), "guides");
    for (material, three, what) in [
        (
            materials.front,
            three!("light_mapper_front.fragment"),
            "front",
        ),
        (materials.back, three!("light_mapper_back.fragment"), "back"),
        (
            front,
            three!("light_mapper_guides_front.fragment"),
            "front guides",
        ),
        (
            back,
            three!("light_mapper_guides_back.fragment"),
            "back guides",
        ),
        (
            materials.resolve,
            three!("light_mapper_resolve_variance.fragment"),
            "resolve with variance",
        ),
    ] {
        let program = NodeBuilder::new().build(&setup(material, &SetupContext::default(), None));
        assert_same_computation(&program.fragment_wgsl, three, what);
    }
}

#[test]
fn a_lit_light_mapper_matches_three() {
    let options = LightMapperOptions {
        lights: vec![
            DirectionalLight::new(Color::from_hex(0xffeecc), 2.0),
            PointLight::new(Color::from_hex(0x88aaff), 30.0, 0.0),
        ],
        ..Default::default()
    };
    let mapper = LightMapper::with_float_sums(true, 200, irradiance, options).unwrap();
    let context = || SetupContext {
        lights: [LightKind::Directional, LightKind::Point]
            .into_iter()
            .enumerate()
            .map(|(index, kind)| LightDesc {
                color_node: None,
                projection: None,
                probe_grid: None,
                ies_map: None,
                index,
                kind,
                shadow_map: None,
            })
            .collect(),
        ..Default::default()
    };
    let materials = mapper.materials();
    let build = |material| NodeBuilder::new().build(&setup(material, &context(), None));
    let front = build(materials.front);
    let three = three!("light_mapper_lit.vertex");
    assert_same(&as_three_spells(&front.vertex_wgsl), three, "lit bake");
    let three = three!("light_mapper_lit_front.fragment");
    assert_same_computation(&front.fragment_wgsl, three, "lit front");
    let three = three!("light_mapper_lit_back.fragment");
    assert_same_computation(&build(materials.back).fragment_wgsl, three, "lit back");
    let three = three!("light_mapper_resolve.fragment");
    check_fragment(materials.resolve, three, "resolve");
}
