//! What a spot light and a projector light project: the lit fragment modules of
//! `webgpu_lights_spotlight` and `webgpu_lights_projector` against three.js r188's own dump of the page
//! (`tests/fixtures/nodes_lights/`, copied verbatim from
//! `tools/dump-webgpu.mjs` output).
//!
//! The light's part of `main()`, from its vector to the term it adds to
//! `directDiffuse`, is compared line by line: the same statements in the same
//! order and the same scopes, including the shadow three builds again in each
//! arm of the `select`. Two things are normalised first. The builders'
//! counters are removed, and a temporary read once is put back where it is
//! read, because three names some that the port writes in place.

use three_rs::lights::{LightColorNode, LightKind};
use three_rs::materials::phong::{LightDesc, LightProjection, ShadowMap};
use three_rs::materials::{setup, SetupContext};
use three_rs::nodes::materialx::mx_worley_noise_float;
use three_rs::nodes::tsl::{color, time};
use three_rs::nodes::{NodeBuilder, NodeRef};
use three_rs::textures::DepthTexture;
use three_rs::{Color, MeshPhongNodeMaterial, Texture};

fn fixture(name: &str) -> String {
    let path = format!(
        "{}/tests/fixtures/nodes_lights/{name}",
        env!("CARGO_MANIFEST_DIR")
    );
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path}: {e}"))
}

/// A builder's temporary, `nodeVar3` or `nodeConst3`, at the start of `text`.
fn temporary(text: &str) -> Option<&str> {
    let digits = ["nodeVar", "nodeConst"]
        .iter()
        .find_map(|prefix| text.strip_prefix(prefix))?;
    let end = digits.trim_start_matches(|c: char| c.is_ascii_digit());
    Some(&text[..text.len() - end.len()])
}

/// Where `name` is read in `text`: not as the start of a longer name.
fn reads(text: &str, name: &str) -> Vec<usize> {
    text.match_indices(name)
        .map(|(at, _)| at)
        .filter(|at| !text[at + name.len()..].starts_with(|c: char| c.is_ascii_digit()))
        .collect()
}

/// `NAME = VALUE;` of a temporary.
fn assignment(line: &str) -> Option<(&str, &str)> {
    let name = temporary(line)?;
    let value = line[name.len()..].strip_prefix(" = ")?;
    Some((name, value.strip_suffix(';')?))
}

/// The light's lines of `main()`, normalised as the module docs say.
fn light_lines(wgsl: &str) -> Vec<String> {
    let body = wgsl.split_once("fn main(").expect("an entry point").1;
    let body = body.split_once('{').expect("a body").1;
    let mut lines: Vec<String> = body
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with("//"))
        .map(|line| line.strip_prefix("let ").unwrap_or(line).to_string())
        .skip_while(|line| !line.contains("normalWorld, normalize("))
        .skip(1)
        // Each accumulator's zero: three declares them together, the port at
        // the first use.
        .filter(|line| !line.ends_with("= vec3<f32>( 0.0, 0.0, 0.0 );"))
        .collect();
    let end = lines
        .iter()
        .position(|line| line.starts_with("directDiffuse = "))
        .expect("the light reaches directDiffuse");
    lines.truncate(end + 1);

    // Last first, so a temporary's own reads are already settled. An
    // assignment is only the value of the reads before the next one, and one
    // with no read there is an arm of an `if`, whose value is not a single
    // expression.
    let mut arms: Vec<String> = Vec::new();
    for i in 0..lines.len() {
        if let Some((name, _)) = assignment(&lines[i]) {
            let next = lines[i + 1..]
                .iter()
                .take_while(|line| assignment(line).is_none_or(|(other, _)| other != name));
            if next.map(|line| reads(line, name).len()).sum::<usize>() == 0 {
                arms.push(name.to_string());
            }
        }
    }
    for i in (0..lines.len()).rev() {
        let line = lines[i].clone();
        let Some((name, value)) = assignment(&line) else {
            continue;
        };
        if arms.iter().any(|arm| arm == name) {
            continue;
        }
        let end = lines[i + 1..]
            .iter()
            .position(|line| assignment(line).is_some_and(|(other, _)| other == name))
            .map_or(lines.len(), |next| i + 1 + next);
        let found: Vec<(usize, usize)> = (i + 1..end)
            .flat_map(|j| reads(&lines[j], name).into_iter().map(move |at| (j, at)))
            .collect();
        if let [(j, at)] = found[..] {
            lines[j].replace_range(at..at + name.len(), value);
            lines.remove(i);
        }
    }

    lines.iter().map(|line| anonymous(line)).collect()
}

/// `line` with the builders' counters removed.
fn anonymous(line: &str) -> String {
    let mut line = line.to_string();
    for (prefix, name) in [
        ("render.nodeUniform", "u"),
        ("object.nodeUniform", "u"),
        ("nodeUniform", "u"),
        ("nodeConst", "n"),
        ("nodeVar", "n"),
        ("fn", "fn"),
    ] {
        let mut parts = line.split(prefix);
        let mut renamed = parts.next().unwrap_or_default().to_string();
        for part in parts {
            renamed.push_str(name);
            renamed.push_str(part.trim_start_matches(|c: char| c.is_ascii_digit()));
        }
        line = renamed;
    }
    line
}

/// The page's statue and ground: a Lambert material under a hemisphere light
/// and one shadowed light projecting `projection`.
fn lit_fragment(kind: LightKind, projection: Option<LightProjection>) -> String {
    let material = MeshPhongNodeMaterial::lambert(Color::from_hex(0xbcbcbc));
    let ctx = SetupContext {
        lights: vec![
            LightDesc {
                color_node: None,
                ies_map: None,
                probe_grid: None,
                index: 0,
                projection: None,
                kind: LightKind::Hemisphere,
                shadow_map: None,
            },
            LightDesc {
                color_node: None,
                ies_map: None,
                probe_grid: None,
                index: 1,
                projection,
                kind,
                shadow_map: Some(ShadowMap::Planar(DepthTexture::new())),
            },
        ],
        ..SetupContext::default()
    };
    NodeBuilder::new()
        .build(&setup(&material, &ctx, None))
        .fragment_wgsl
}

#[track_caller]
fn assert_matches(ours: &str, three: &str) {
    let (a, b) = (light_lines(ours), light_lines(&fixture(three)));
    for (i, (ours_line, three_line)) in a.iter().zip(&b).enumerate() {
        assert_eq!(ours_line, three_line, "line {i} of the light\n{ours}");
    }
    assert_eq!(a.len(), b.len(), "\n{ours}");
    assert!(a.len() > 20, "the comparison covers the light: {a:#?}");
}

/// `SpotLight.map`.
#[test]
fn a_spot_light_map_matches_three() {
    let map = LightProjection::Map(Texture::new(1, 1, None));
    assert_matches(
        &lit_fragment(LightKind::Spot, Some(map)),
        "webgpu_lights_spotlight_m03_lit.wgsl",
    );
}

/// The body of `sdBox`, the one function of a `p` and a `b`. The port declares
/// its temporary ahead of the assignment.
fn sd_box(wgsl: &str) -> Vec<String> {
    let body = wgsl
        .split_once("( p : vec2<f32>, b : vec2<f32> ) -> f32 {")
        .expect("sdBox")
        .1;
    body.lines()
        .map(str::trim)
        .take_while(|line| *line != "}")
        .filter(|line| !line.is_empty() && !line.starts_with("var "))
        .map(|line| anonymous(line.strip_prefix("let ").unwrap_or(line)))
        .collect()
}

/// `ProjectorLight`: its attenuation, ahead of the shadow, and the page's
/// `causticEffect` as its `colorNode`.
#[test]
fn a_projector_light_matches_three() {
    let caustic_effect = LightColorNode::new(|projector_uv: NodeRef| {
        mx_worley_noise_float(projector_uv.mul(10.0).add(time()), 1.0, 0)
            .pow(2.0)
            .mul(color(0x5abcd8))
            .mul(2.0)
    });
    let three = "webgpu_lights_projector_m03_lit.wgsl";
    let wgsl = lit_fragment(
        LightKind::Projector,
        Some(LightProjection::ColorNode(caustic_effect)),
    );
    assert_matches(&wgsl, three);

    let lines = light_lines(&wgsl);
    let at = |text: &str| lines.iter().position(|line| line.contains(text));
    let attenuation = at("acos( u )").expect("the comparison covers the attenuation");
    assert!(attenuation < at("textureSampleCompare(").unwrap());
    assert_eq!(sd_box(&wgsl), sd_box(&fixture(three)));
}

/// `SpotLight.colorNode` is called with the projected coordinate, and a
/// `vec3` keeps the light colour a `vec3`.
#[test]
fn a_spot_light_color_node_multiplies_the_light_inside_its_frustum() {
    let color_node = LightColorNode::new(|light_coord: NodeRef| light_coord.mul(0.25));
    let wgsl = lit_fragment(
        LightKind::Spot,
        Some(LightProjection::ColorNode(color_node)),
    );
    let lines = light_lines(&wgsl);
    // In the first arm only, on the perspective-divided coordinate.
    let tinted: Vec<&String> = lines
        .iter()
        .filter(|line| line.ends_with("* ( n * vec3<f32>( 0.25 ) ) );"))
        .collect();
    assert_eq!(tinted.len(), 1, "\n{wgsl}");
    assert!(
        lines
            .last()
            .unwrap()
            .starts_with("directDiffuse = ( directDiffuse + "),
        "\n{wgsl}"
    );
}
