//! WGSL gates for `SpotLight.map`, `spotLight.colorNode`, `IESSpotLight` and
//! `ProjectorLight` against three.js 5f610f5 (`SpotLightNode`,
//! `IESSpotLightNode`, `ProjectorLightNode`; `tests/fixtures/spot_light_maps/`):
//!
//! ```sh
//! node tools/dump-webgpu.mjs spot_light_maps \
//!   --html tools/dump-pages/spot_light_maps.html \
//!   --out target/dumps/spot_light_maps
//! ```
//!
//! No GPU is needed: these compare generated WGSL.
//! `tests/renderer_spot_light_maps.rs` renders the same lights.

use std::collections::HashMap;

use three_rs::lights::{LightKind, SpotLightColorNode};
use three_rs::materials::phong::LightDesc;
use three_rs::materials::spot_light::SpotLightMaps;
use three_rs::materials::{setup, MeshBasicNodeMaterial, SetupContext};
use three_rs::math::Color;
use three_rs::nodes::tsl::{float, vec3_join};
use three_rs::nodes::NodeBuilder;
use three_rs::textures::Texture;

/// The page's `dataTexture( 8, 4, RGBAFormat )`.
fn color_map() -> Texture {
    Texture::data_rgba8(8, 4, vec![128; 8 * 4 * 4])
}

/// The page's `dataTexture( 180, 1, RedFormat )`.
fn ies_map() -> Texture {
    Texture::data_r8(180, 1, &[128; 180])
}

fn fragment(kind: LightKind, spot: SpotLightMaps) -> String {
    for map in [&spot.map, &spot.ies_map].into_iter().flatten() {
        map.set_min_filter(three_rs::textures::MinFilter::Linear);
        map.set_mag_filter(three_rs::textures::TextureFilter::Linear);
    }
    let ctx = SetupContext {
        lights: vec![LightDesc {
            index: 0,
            kind,
            spot,
            shadow_map: None,
        }],
        ..SetupContext::default()
    };
    let material = MeshBasicNodeMaterial::phong(Color::from_hex(0xffffff));
    let flow = setup(&material, &ctx, None);
    NodeBuilder::new()
        .with_output_components(4)
        .build(&flow)
        .fragment_wgsl
}

/// The statements that light the surface: `main` from the emissive assignment
/// to the `directDiffuse` accumulation, less the differences `docs/nodes.md`
/// §8 lists: `var` against `let`, a temporary for a value read once, the
/// `NORMAL_normalView` pair, `vec2( a, a )` against `vec2( a )`, and numbering.
fn light_code(wgsl: &str) -> String {
    let main = &wgsl[wgsl.find("@fragment").expect("a fragment stage")..];
    let lines: Vec<&str> = main
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .collect();
    let start = lines
        .iter()
        .position(|line| line.starts_with("EmissiveColor = "))
        .expect("the emissive assignment")
        + 1;
    let end = lines
        .iter()
        .rposition(|line| line.starts_with("directDiffuse = ( "))
        .expect("the direct diffuse accumulation");
    let code: Vec<String> = lines[start..=end]
        .iter()
        .filter(|line| !(line.starts_with("var nodeVar") && !line.contains('=')))
        .map(|line| {
            let line = line.strip_prefix("let ").unwrap_or(line);
            // `var nodeVar0 : f32 = 0.0;` and `nodeVar0 = 0.0;` declare alike.
            match line.strip_prefix("var ").and_then(|l| l.split_once(" : ")) {
                Some((name, rest)) => {
                    let value = rest.split_once(" = ").expect("an initialiser").1;
                    format!("{name} = {value}")
                }
                None => line.to_owned(),
            }
        })
        .collect();
    let code = code
        .join("\n")
        .replace(
            "NORMAL_normalView = normalViewGeometry;\nnormalView = NORMAL_normalView;",
            "normalView = normalViewGeometry;",
        )
        .replace("vec2<f32>( 0.5, 0.5 )", "vec2<f32>( 0.5 )")
        .replace("vec2<f32>( 0.0, 0.0 )", "vec2<f32>( 0.0 )");
    renumber(&inline_single_use(&code))
}

/// Folds every local with one assignment and one read into its reader.
fn inline_single_use(code: &str) -> String {
    let mut lines: Vec<String> = code.lines().map(str::to_owned).collect();
    let mut at = 0;
    while at < lines.len() {
        let assignment = lines[at]
            .split_once(" = ")
            .filter(|(name, _)| name.starts_with("nodeVar") || name.starts_with("nodeConst"))
            .map(|(name, value)| (name.to_owned(), value.trim_end_matches(';').to_owned()));
        if let Some((name, value)) = assignment {
            let uses: Vec<(usize, usize)> = lines
                .iter()
                .enumerate()
                .flat_map(|(i, line)| occurrences(line, &name).into_iter().map(move |c| (i, c)))
                .collect();
            if let [(definition, 0), (reader, column)] = uses[..] {
                if definition == at && column > 0 {
                    lines[reader].replace_range(column..column + name.len(), &value);
                    lines.remove(at);
                    continue;
                }
            }
        }
        at += 1;
    }
    lines.join("\n")
}

/// Where the whole identifier `name` occurs in `line`.
fn occurrences(line: &str, name: &str) -> Vec<usize> {
    line.match_indices(name)
        .map(|(at, _)| at)
        .filter(|at| !line[at + name.len()..].starts_with(|c: char| c.is_ascii_digit()))
        .collect()
}

fn renumber(code: &str) -> String {
    const PREFIXES: [(&str, &str); 3] = [
        ("nodeUniform", "uniform"),
        ("nodeVar", "local"),
        ("nodeConst", "local"),
    ];
    let mut names: HashMap<String, String> = HashMap::new();
    let mut counts: HashMap<&str, usize> = HashMap::new();
    let mut out = String::with_capacity(code.len());
    let mut rest = code;
    while let Some((at, (prefix, namespace))) = PREFIXES
        .iter()
        .filter_map(|p| rest.find(p.0).map(|at| (at, *p)))
        .min_by_key(|(at, _)| *at)
    {
        out.push_str(&rest[..at]);
        let digits = rest[at + prefix.len()..]
            .bytes()
            .take_while(u8::is_ascii_digit)
            .count();
        let end = at + prefix.len() + digits;
        let name = names.entry(rest[at..end].to_owned()).or_insert_with(|| {
            let count = counts.entry(namespace).or_default();
            *count += 1;
            format!("{namespace}{count}")
        });
        out.push_str(name);
        rest = &rest[end..];
    }
    out.push_str(rest);
    out
}

/// Three's light code with a `vec4` projection rewritten as the port writes it
/// (`docs/nodes.md` §43): `( vec4( color, 1 ) * tap )` is `( color * tap.xyz )`,
/// and everything the widening reached goes back to `vec3`.
fn without_vec4_widening(code: &str) -> String {
    let mut code = code
        .replace(
            "directDiffuse = ( vec4<f32>( directDiffuse, 1.0 ) + ",
            "directDiffuse = ( directDiffuse + ",
        )
        .replace(
            "vec4<f32>( ( DiffuseColor.xyz * vec3<f32>( 0.3183098861837907 ) ), 1.0 ) ) ).xyz;",
            "( DiffuseColor.xyz * vec3<f32>( 0.3183098861837907 ) ) ) );",
        )
        .replace("( vec4<f32>( clamp( dot(", "( vec3<f32>( clamp( dot(");
    for line in code.clone().lines() {
        let Some((name, value)) = line.split_once(" = ") else {
            continue;
        };
        let narrowed = if let Some(value) = value.strip_prefix("( vec4<f32>( ") {
            let Some((color, tap)) = value.split_once(", 1.0 ) * ") else {
                continue;
            };
            let tap = tap.strip_suffix(" );").expect("the product closes");
            format!("{name} = ( {color} * {tap}.xyz );")
        } else if let Some(color) = value
            .strip_prefix("vec4<f32>( ")
            .and_then(|value| value.strip_suffix(", 1.0 );"))
        {
            format!("{name} = {color};")
        } else {
            continue;
        };
        code = code.replace(line, &narrowed);
    }
    code
}

fn assert_same(name: &str, ours: &str, theirs: &str) {
    assert_eq!(
        ours, theirs,
        "{name} differs from three.js 5f610f5\n--- port ---\n{ours}\n--- three ---\n{theirs}"
    );
}

macro_rules! fixture {
    ($name:literal) => {
        include_str!(concat!("fixtures/spot_light_maps/", $name, ".wgsl"))
    };
}

#[test]
fn spot_light_map_matches_three() {
    let ours = fragment(
        LightKind::Spot,
        SpotLightMaps {
            map: Some(color_map()),
            ..Default::default()
        },
    );
    let theirs = without_vec4_widening(&light_code(fixture!("spot_map")));
    assert_same("SpotLight.map", &light_code(&ours), &theirs);
}

#[test]
fn spot_light_color_node_matches_three_and_wins_over_the_map() {
    // The page's `Fn( ( [ coord ] ) => vec3( coord.xy, 0.5 ) )`.
    let color_node = SpotLightColorNode::new(|coord| vec3_join(vec![coord.xy(), float(0.5)]));
    for map in [None, Some(color_map())] {
        let ours = fragment(
            LightKind::Spot,
            SpotLightMaps {
                map,
                color_node: Some(color_node.clone()),
                ..Default::default()
            },
        );
        assert_same(
            "SpotLight.colorNode",
            &light_code(&ours),
            &light_code(fixture!("spot_color_node")),
        );
    }
}

#[test]
fn ies_spot_light_matches_three() {
    let ours = fragment(
        LightKind::IesSpot,
        SpotLightMaps {
            ies_map: Some(ies_map()),
            ..Default::default()
        },
    );
    assert_same(
        "IESSpotLight",
        &light_code(&ours),
        &light_code(fixture!("ies_spot")),
    );
}

#[test]
fn ies_spot_light_with_a_map_matches_three() {
    let ours = fragment(
        LightKind::IesSpot,
        SpotLightMaps {
            map: Some(color_map()),
            ies_map: Some(ies_map()),
            ..Default::default()
        },
    );
    let theirs = without_vec4_widening(&light_code(fixture!("ies_spot_map")));
    assert_same("IESSpotLight.map", &light_code(&ours), &theirs);
}

#[test]
fn ies_spot_light_without_a_profile_is_a_spot_light() {
    let ours = light_code(&fragment(LightKind::IesSpot, SpotLightMaps::default()));
    assert_same(
        "IESSpotLight with no iesMap",
        &ours,
        &light_code(fixture!("ies_spot_no_profile")),
    );
    assert_eq!(
        ours,
        light_code(&fragment(LightKind::Spot, SpotLightMaps::default()))
    );
}

#[test]
fn projector_light_matches_three() {
    let ours = fragment(LightKind::Projector, SpotLightMaps::default());
    assert_same(
        "ProjectorLight",
        &light_code(&ours),
        &light_code(fixture!("projector")),
    );
}

#[test]
fn projector_light_with_a_map_matches_three() {
    let ours = fragment(
        LightKind::Projector,
        SpotLightMaps {
            map: Some(color_map()),
            ..Default::default()
        },
    );
    let theirs = without_vec4_widening(&light_code(fixture!("projector_map")));
    assert_same("ProjectorLight.map", &light_code(&ours), &theirs);
}
