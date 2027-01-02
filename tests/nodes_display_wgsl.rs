//! #144's dump gate: the fragment WGSL each ported display node generates,
//! against three.js r187dev's own dump of the page that uses it
//! (`tests/fixtures/nodes_display/`, copied verbatim from
//! `tools/dump-webgpu.mjs` output). One gate, the 3dlut page's smoke, is
//! over a vertex `main()` instead.
//!
//! The comparison is structural, not byte-for-byte. r187dev spells a
//! single-use value `let nodeConstN = …;` where the port declares a
//! `nodeVarN` (see `docs/nodes.md`), and counters that have run for the whole
//! page number three's uniforms, so names and declaration style cannot be
//! compared. What is compared, over the `main()` body — or, for the two nodes
//! three only dumps inside a larger material, over the node's loop, and for
//! the OIT pass's lit materials over the tail of `main()` past the lighting —
//! is what decides the pixels:
//!
//! - every built-in call, as a multiset (`textureSample` ×9, `dot` ×9, …),
//!   so a missed or duplicated tap or a different function shows;
//! - every float literal, as a multiset at f32 precision, so the kernels,
//!   coefficients and constants are the same numbers;
//! - the control flow: `if`, `else` and loop headers, with names removed;
//! - for whole-body quads, the texture and sampler binding types.

#[path = "display/materials.rs"]
mod materials;
#[path = "../examples/webgpu_hdr.rs"]
#[allow(dead_code)]
mod webgpu_hdr;
#[path = "../examples/webgpu_lights_ies_spotlight.rs"]
#[allow(dead_code)]
mod webgpu_lights_ies_spotlight;
#[path = "../examples/webgpu_lights_rectarealight.rs"]
#[allow(dead_code)]
mod webgpu_lights_rectarealight;
#[path = "../examples/webgpu_materials_envmaps_bpcem.rs"]
#[allow(dead_code)]
mod webgpu_materials_envmaps_bpcem;
#[path = "../examples/webgpu_materials_retroreflection.rs"]
#[allow(dead_code)]
mod webgpu_materials_retroreflection;
#[path = "../examples/webgpu_mrt_mask.rs"]
#[allow(dead_code)]
mod webgpu_mrt_mask;
#[path = "../examples/webgpu_particles_soft.rs"]
#[allow(dead_code)]
mod webgpu_particles_soft;
#[path = "../examples/webgpu_postprocessing_3dlut.rs"]
#[allow(dead_code)]
mod webgpu_postprocessing_3dlut;
#[path = "../examples/webgpu_refraction.rs"]
#[allow(dead_code)]
mod webgpu_refraction;
#[path = "../examples/webgpu_skinning_instancing.rs"]
#[allow(dead_code)]
mod webgpu_skinning_instancing;
#[path = "../examples/webgpu_skinning_instancing_individual.rs"]
#[allow(dead_code)]
mod webgpu_skinning_instancing_individual;
#[path = "../examples/webgpu_unwrap.rs"]
#[allow(dead_code)]
mod webgpu_unwrap;

use std::collections::{BTreeMap, HashSet};

use three_rs::lights::{IesMap, LightKind, ShadowFilter, ShadowFilterMap};
use three_rs::materials::environment::Environment;
use three_rs::materials::phong::{LightDesc, ShadowMap};
use three_rs::materials::{setup, SetupContext};
use three_rs::nodes::pmrem_node::PmremEnvironment;
use three_rs::nodes::NodeBuilder;

/// The part of a fragment module the fingerprint is taken over.
#[derive(Clone, Copy)]
enum Region {
    /// `// code` to `return output;` in `main()`.
    Body,
    /// The first loop in `main()` through the statement after it.
    Loop,
    /// The body of the named WGSL `fn`, through its `return` — for a node
    /// that is one `Fn()` with a layout, where `main()` is only the call.
    Function(&'static str),
    /// `main()` from the first statement containing the text to `return
    /// output;` — the tail of a lit material, past the lighting.
    From(&'static str),
    /// The one statement in `main()` containing the text.
    Statement(&'static str),
    /// `// code` to `return varyings;` in the vertex `main()`.
    Vertex,
}

/// The layout functions a [`Region::Function`] names by their name in three's
/// source. Since r188 they are emitted as `fnN`, so each is found by the start
/// of its parameter list instead, in the port's module and in three's.
const LAYOUT_PARAMETERS: [(&str, &str); 8] = [
    ("contrastCurve", "( value : f32, power : f32 )"),
    ("getScreenPositionFromClip", "( clipPosition : vec4<f32> )"),
    ("SampleGGXVNDF", "( V : vec3<f32>, ax : f32"),
    ("equirectUvToDir", "( uv : vec2<f32> ) -> vec3<f32>"),
    ("equirectDirPdf", "( direction : vec3<f32> ) -> f32"),
    ("misPowerHeuristic", "( pdfA : f32, pdfB : f32 )"),
    (
        "getSpecularDominantFactor",
        "( NoV : f32, roughness : f32 )",
    ),
    ("evalIridescence", "( outsideIOR : f32, eta2 : f32"),
];

/// Where `fn name` starts in `wgsl`.
fn function_start(wgsl: &str, name: &str) -> Option<usize> {
    if let Some(start) = wgsl.find(&format!("fn {name} (")) {
        return Some(start);
    }
    let (_, parameters) = LAYOUT_PARAMETERS.iter().find(|(n, _)| *n == name)?;
    wgsl.match_indices("fn fn")
        .map(|(start, _)| start)
        .find(|&start| {
            wgsl[start + "fn fn".len()..]
                .trim_start_matches(|c: char| c.is_ascii_digit())
                .trim_start()
                .starts_with(parameters)
        })
}

fn region(wgsl: &str, which: Region) -> String {
    if let Region::Function(name) = which {
        let start = function_start(wgsl, name).unwrap_or_else(|| panic!("no fn {name}"));
        let body = &wgsl[start..];
        let body = &body[body.find('{').expect("a body")..];
        let mut depth = 0i32;
        for (i, c) in body.char_indices() {
            match c {
                '{' => depth += 1,
                '}' => {
                    depth -= 1;
                    if depth == 0 {
                        return body[..=i].to_string();
                    }
                }
                _ => {}
            }
        }
        panic!("fn {name} is not closed");
    }
    if let Region::Vertex = which {
        let main = &wgsl[wgsl.find("@vertex").expect("a vertex entry point")..];
        let body = &main[main.find("// code").expect("a code section")..];
        return body[..body.find("return varyings;").expect("a return")].to_string();
    }
    let main = &wgsl[wgsl.find("@fragment").expect("a fragment entry point")..];
    let body = &main[main.find("// code").expect("a code section")..];
    let body = &body[..body.find("return output;").expect("a return")];
    match which {
        Region::Body => body.to_string(),
        Region::Function(_) | Region::Vertex => unreachable!(),
        Region::From(text) => {
            let start = body
                .find(text)
                .unwrap_or_else(|| panic!("no {text:?} in main()"));
            let start = body[..start].rfind('\n').map_or(0, |i| i + 1);
            body[start..].to_string()
        }
        Region::Statement(text) => body
            .lines()
            .find(|line| line.contains(text))
            .unwrap_or_else(|| panic!("no {text:?} in main()"))
            .to_string(),
        Region::Loop => {
            let start = body.find("for (").expect("a loop");
            let mut depth = 0i32;
            let mut end = start;
            for (i, c) in body[start..].char_indices() {
                match c {
                    '{' => depth += 1,
                    '}' => {
                        depth -= 1;
                        if depth == 0 {
                            end = start + i + 1;
                            break;
                        }
                    }
                    _ => {}
                }
            }
            // …and the division by the tap count that follows it.
            let after = &body[end..];
            let next = after.find(';').map(|i| i + 1).unwrap_or(0);
            body[start..end + next].to_string()
        }
    }
}

fn is_ident_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_'
}

/// Names the two builders choose for themselves, which are not calls to
/// anything that affects the result.
fn is_generated_name(name: &str) -> bool {
    ["nodeVar", "nodeConst", "nodeUniform", "nodeVarying", "fn"]
        .iter()
        .any(|prefix| {
            name.strip_prefix(prefix)
                .is_some_and(|rest| rest.is_empty() || rest.chars().all(|c| c.is_ascii_digit()))
        })
}

/// The functions `wgsl` declares itself. Since r188 a `Fn()` layout carries no
/// name, so three calls every one of them `fnN` where the port (and three's
/// older dumps) say `agxToneMapping`: which name a module gives its own
/// function is the builder's choice, not part of the fingerprint.
fn declared_functions(wgsl: &str) -> HashSet<String> {
    wgsl.lines()
        .filter_map(|line| line.trim_start().strip_prefix("fn "))
        .filter_map(|rest| rest.split([' ', '(']).next())
        .map(str::to_string)
        .collect()
}

/// `wgsl` with the function whose parameter list starts with `parameters`
/// called `name`, for a [`Region::Function`] of an r188 dump, whose layout
/// functions are all `fnN`.
fn with_function_named(wgsl: &str, parameters: &str, name: &str) -> String {
    let generated = wgsl
        .lines()
        .filter_map(|line| line.trim_start().strip_prefix("fn "))
        .filter_map(|rest| rest.split_once(' '))
        .find(|(_, rest)| rest.starts_with(parameters))
        .map(|(generated, _)| generated)
        .unwrap_or_else(|| panic!("no function takes {parameters}"));
    wgsl.replace(&format!("{generated} ("), &format!("{name} ("))
        .replace(&format!("{generated}("), &format!("{name}("))
}

/// [`with_function_named`] for a function whose parameter list another one
/// shares: the one whose body holds `text`.
fn with_function_holding_named(wgsl: &str, text: &str, name: &str) -> String {
    let at = wgsl
        .find(text)
        .unwrap_or_else(|| panic!("no function holds {text}"));
    let generated = wgsl[..at]
        .lines()
        .rev()
        .find_map(|line| line.trim_start().strip_prefix("fn "))
        .and_then(|rest| rest.split_once(' '))
        .map(|(generated, _)| generated)
        .unwrap_or_else(|| panic!("no function holds {text}"));
    wgsl.replace(&format!("{generated} ("), &format!("{name} ("))
        .replace(&format!("{generated}("), &format!("{name}("))
}

/// The `StructTypeN`s `wgsl` declares, by their members. The number is the
/// order the builder met the types in, so a constructor is counted under what
/// it constructs: `struct { color : vec4<f32>, frameWeight : f32 }`.
fn declared_structs(wgsl: &str) -> BTreeMap<String, String> {
    wgsl.split("struct StructType")
        .skip(1)
        .filter_map(|rest| {
            let (number, rest) = rest.split_once(" {")?;
            let (members, _) = rest.split_once('}')?;
            let members: Vec<&str> = members.split_whitespace().collect();
            Some((
                format!("StructType{number}"),
                format!("struct {{ {} }}", members.join(" ")),
            ))
        })
        .collect()
}

#[derive(Debug, PartialEq, Default)]
struct Fingerprint {
    calls: BTreeMap<String, usize>,
    floats: BTreeMap<String, usize>,
    flow: Vec<String>,
    bindings: Vec<String>,
}

fn fingerprint(wgsl: &str, which: Region) -> Fingerprint {
    let text = region(wgsl, which);
    let mut print = Fingerprint::default();
    let declared = declared_functions(wgsl);
    let structs = declared_structs(wgsl);

    let chars: Vec<char> = text.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c.is_ascii_alphabetic() || c == '_' {
            let start = i;
            while i < chars.len() && is_ident_char(chars[i]) {
                i += 1;
            }
            let name: String = chars[start..i].iter().collect();
            let mut j = i;
            while j < chars.len() && chars[j] == ' ' {
                j += 1;
            }
            let is_call = j < chars.len() && chars[j] == '(';
            let keyword = matches!(name.as_str(), "if" | "for" | "while");
            if is_call && !keyword && !is_generated_name(&name) && !declared.contains(&name) {
                let name = structs.get(&name).cloned().unwrap_or(name);
                *print.calls.entry(name).or_default() += 1;
            }
            continue;
        }
        if c.is_ascii_digit() {
            let start = i;
            while i < chars.len() && (chars[i].is_ascii_digit() || chars[i] == '.') {
                i += 1;
            }
            if i < chars.len() && (chars[i] == 'e' || chars[i] == 'E') {
                i += 1;
                if i < chars.len() && (chars[i] == '-' || chars[i] == '+') {
                    i += 1;
                }
                while i < chars.len() && chars[i].is_ascii_digit() {
                    i += 1;
                }
            }
            let literal: String = chars[start..i].iter().collect();
            let negative = start > 0 && chars[start - 1] == '-' && {
                // A unary minus: `( -1.0` or `, -0.01`, not `a - 1.0`.
                let before = chars[..start - 1].iter().rev().find(|c| **c != ' ');
                matches!(before, Some('(') | Some(','))
            };
            if literal.contains('.') {
                let value: f32 = literal.parse().expect("a float literal");
                let value = if negative { -value } else { value };
                *print.floats.entry(format!("{value:?}")).or_default() += 1;
            }
            continue;
        }
        i += 1;
    }

    for line in text.lines() {
        let line = line.trim();
        if line.starts_with("if (") || line.starts_with("} else") {
            print
                .flow
                .push(if line.starts_with("if") { "if" } else { "else" }.to_string());
        } else if line.starts_with("for (") {
            // Names out, shape in: `for ( var i : i32 = …; i <= …; i ++ )`
            // becomes `for var : i32 <= ++`.
            let ty = line
                .split(':')
                .nth(1)
                .and_then(|rest| rest.split_whitespace().next())
                .unwrap_or("");
            let condition = ["<=", "<"]
                .into_iter()
                .find(|op| line.contains(&format!(" {op} ")))
                .unwrap_or("?");
            let step = if line.contains("++") { "++" } else { "+= 1." };
            print.flow.push(format!("for {ty} {condition} {step}"));
        }
    }

    if matches!(which, Region::Body | Region::From(_)) {
        let mut bindings: Vec<String> = wgsl
            .lines()
            .filter(|line| line.contains("var nodeUniform") || line.contains("var<uniform>"))
            .map(|line| {
                let ty = line
                    .rsplit(':')
                    .next()
                    .unwrap_or("")
                    .trim()
                    .trim_end_matches(';');
                if line.contains("var<uniform>") {
                    "uniform".to_string()
                } else {
                    ty.to_string()
                }
            })
            .collect();
        bindings.sort();
        print.bindings = bindings;
    }
    print
}

fn fixture(name: &str) -> String {
    let path = format!(
        "{}/tests/fixtures/nodes_display/{name}",
        env!("CARGO_MANIFEST_DIR")
    );
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path}: {e}"))
}

fn check(label: &str, which: Region) {
    check_against(label, which, |three| three);
}

/// [`check`] with the fixture's functions given their names by `named`.
fn check_named(label: &str, which: Region, named: impl Fn(&str) -> String) {
    check_against(label, which, |three| named(&three));
}

/// [`check`] of a function with a layout: three calls it `fnN`, so the dump's
/// is found by the start of its parameter list and given the port's name, and
/// so is the port's unless it already calls the function `name`.
fn check_function(label: &str, parameters: &str, name: &'static str) {
    let quads = materials::display_quads();
    let quad = quads
        .iter()
        .find(|quad| quad.label == label)
        .unwrap_or_else(|| panic!("no display quad {label}"));
    let mut ours = quad_wgsl(label);
    if !ours.contains(&format!("fn {name} (")) {
        ours = with_function_named(&ours, parameters, name);
    }
    let three = with_function_named(&fixture(quad.fixture), parameters, name);
    assert_eq!(
        fingerprint(&ours, Region::Function(name)),
        fingerprint(&three, Region::Function(name)),
        "{label}: fn {name} (left) differs from three's {}\n\n{ours}",
        quad.fixture
    );
}

fn check_against(label: &str, which: Region, three: impl Fn(String) -> String) {
    let quads = materials::display_quads();
    let quad = quads
        .iter()
        .find(|quad| quad.label == label)
        .unwrap_or_else(|| panic!("no display quad {label}"));
    let flow = setup(&quad.material, &SetupContext::default(), None);
    let program = NodeBuilder::new().build(&flow);
    let ours = fingerprint(&program.fragment_wgsl, which);
    let three = fingerprint(&three(fixture(quad.fixture)), which);
    assert_eq!(
        ours, three,
        "{label}: the port's fingerprint (left) differs from three's {}\n\n{}",
        quad.fixture, program.fragment_wgsl
    );
}

#[test]
fn gaussian_blur_horizontal_matches_three() {
    check("gaussian_blur_horizontal", Region::Body);
}

#[test]
fn gaussian_blur_vertical_matches_three() {
    check("gaussian_blur_vertical", Region::Body);
}

#[test]
fn sobel_matches_three() {
    check("sobel", Region::Body);
}

#[test]
fn dot_screen_matches_three() {
    check("dot_screen", Region::Body);
}

#[test]
fn rgb_shift_matches_three() {
    check("rgb_shift", Region::Body);
}

#[test]
fn fxaa_matches_three() {
    check("fxaa", Region::Body);
}

#[test]
fn chromatic_aberration_matches_three() {
    check("chromatic_aberration", Region::Body);
}

#[test]
fn after_image_matches_three() {
    check("after_image", Region::Body);
}

#[test]
fn pixelation_matches_three() {
    check("pixelation", Region::Body);
}

#[test]
fn box_blur_loops_match_three() {
    check("box_blur", Region::Loop);
}

/// Not a display node but the screen reads they share (#169): the
/// refractor's `backdropNode` — `viewportSharedTexture( viewportSafeUV(
/// screenUV + offset ) )`, with `viewportSafeUV`'s depth load and
/// `linearDepth` compare — blended in by `LightsNode` under the page's four
/// point lights.
#[test]
fn refraction_backdrop_matches_three() {
    let floor_normal = three_rs::Texture::new(2, 2, Some(vec![0; 16]));
    let material = webgpu_refraction::refractor_material(&floor_normal);
    let ctx = SetupContext {
        lights: (0..4)
            .map(|index| LightDesc {
                color_node: None,
                index,
                projection: None,
                kind: LightKind::Point,
                ies_map: None,
                shadow_map: None,
                probe_grid: None,
            })
            .collect(),
        ..SetupContext::default()
    };
    let program = NodeBuilder::new().build(&setup(&material, &ctx, None));
    let ours = fingerprint(&program.fragment_wgsl, Region::Body);
    let three = fingerprint(
        &fixture("webgpu_refraction_m06_refractor.wgsl"),
        Region::Body,
    );
    assert_eq!(ours, three, "\n{}", program.fragment_wgsl);
}

/// `count` `RectAreaLight`s, with the float tables a device with
/// `float32-filterable` samples: the dumps' device.
fn rect_area_lights(count: usize) -> SetupContext {
    let ltc = three_rs::addons::lights::RectAreaLightTexturesLib::init();
    SetupContext {
        lights: (0..count)
            .map(|index| LightDesc {
                color_node: None,
                projection: None,
                probe_grid: None,
                index,
                kind: LightKind::RectArea,
                ies_map: None,
                shadow_map: None,
            })
            .collect(),
        ltc: Some(three_rs::lights::LtcPair {
            ltc_1: ltc.float_1,
            ltc_2: ltc.float_2,
        }),
        ..SetupContext::default()
    }
}

/// Not a display node: `RectAreaLightNode.setupDirectRectArea()` and
/// `PhysicalLightingModel.directRectArea()`, over the whole `main()` of the
/// two lit materials of `webgpu_lights_rectarealight`.
#[test]
fn rect_area_lights_match_three() {
    for (material, fixture_name) in [
        (
            webgpu_lights_rectarealight::floor_material(),
            "webgpu_lights_rectarealight_m01_floor.wgsl",
        ),
        (
            webgpu_lights_rectarealight::knot_material(),
            "webgpu_lights_rectarealight_m03_knot.wgsl",
        ),
    ] {
        let program = NodeBuilder::new().build(&setup(&material, &rect_area_lights(3), None));
        assert_eq!(
            fingerprint(&program.fragment_wgsl, Region::Body),
            fingerprint(&fixture(fixture_name), Region::Body),
            "{fixture_name}\n{}",
            program.fragment_wgsl
        );
        // The fingerprint drops operators, and which corner is which is only
        // signs: the four corners of the first light in three's order.
        let signs = |wgsl: &str| -> Vec<String> {
            wgsl.lines()
                .filter(|line| line.contains("cameraViewMatrix") && line.contains("0.0 ) ).xyz"))
                .map(|line| {
                    line.match_indices(" + ( ")
                        .map(|(i, _)| (i, '+'))
                        .chain(line.match_indices(" - ( ").map(|(i, _)| (i, '-')))
                        .collect::<BTreeMap<_, _>>()
                        .into_values()
                        .collect()
                })
                .collect()
        };
        let three = signs(&fixture(fixture_name));
        assert_eq!(three[..4], ["+-", "--", "-+", "++"], "{fixture_name}");
        assert_eq!(signs(&program.fragment_wgsl), three, "{fixture_name}");
    }
}

/// The clearcoat branch of `directRectArea()`, dumped from
/// `tools/dump-pages/rect_area_clearcoat.html`.
#[test]
fn a_rect_area_light_on_a_clearcoat_matches_three() {
    let mut material =
        three_rs::MeshPhysicalNodeMaterial::physical(three_rs::Color::from_hex(0x804020), 0.6, 0.2);
    material.clearcoat = 1.0;
    material.clearcoat_roughness = 0.1;
    let program = NodeBuilder::new().build(&setup(&material, &rect_area_lights(1), None));
    let ours = fingerprint(&program.fragment_wgsl, Region::Body);
    let three = fingerprint(&fixture("rect_area_clearcoat_m01.wgsl"), Region::Body);
    assert_eq!(ours, three, "\n{}", program.fragment_wgsl);
}

/// Not a display node: the retroreflective lobe of `PhysicalLightingModel`
/// and `EnvironmentNode`, over the whole `main()` of the bands of
/// `webgpu_materials_retroreflection`: two point lights, the night
/// environment and the fog.
#[test]
fn retroreflective_bands_match_three() {
    let light = |index| LightDesc {
        color_node: None,
        projection: None,
        probe_grid: None,
        index,
        kind: LightKind::Point,
        ies_map: None,
        shadow_map: None,
    };
    let environment = PmremEnvironment::from_equirectangular(&three_rs::Texture::new(4, 2, None));
    let context = SetupContext {
        lights: vec![light(0), light(1)],
        environment: Some(Environment::Pmrem(environment.handle())),
        ..SetupContext::default()
    };
    let fog = three_rs::Fog::new(three_rs::Color::from_hex(0x0f131a), 4.0, 18.0);
    let fog = three_rs::SceneFog::from(fog).node();
    let material = webgpu_materials_retroreflection::band_material();
    let program = NodeBuilder::new().build(&setup(&material, &context, Some(&fog)));

    let three = fixture("webgpu_materials_retroreflection_m14_band.wgsl");
    assert_eq!(
        fingerprint(&program.fragment_wgsl, Region::Body),
        fingerprint(&three, Region::Body),
        "\n{}",
        program.fragment_wgsl
    );
}

/// Not a display node: a material's own `envNode`, a PMREM read along an
/// explicit uv for both the radiance and the irradiance, over the whole
/// `main()` of `webgpu_materials_envmaps_bpcem`'s floor.
#[test]
fn box_projected_floor_matches_three() {
    let environment = PmremEnvironment::new(&three_rs::CubeTexture::render_target(
        4,
        three_rs::textures::TextureType::HalfFloat,
    ));
    let material = webgpu_materials_envmaps_bpcem::ground_material(
        &environment,
        &three_rs::Texture::new(4, 4, None),
        &three_rs::nodes::tsl::uniform_value(three_rs::nodes::Type::F32, vec![0.25]),
        true,
    );
    let program = NodeBuilder::new().build(&setup(&material, &rect_area_lights(2), None));
    assert_eq!(
        fingerprint(&program.fragment_wgsl, Region::Body),
        fingerprint(
            &fixture("webgpu_materials_envmaps_bpcem_m13_floor.wgsl"),
            Region::Body
        ),
        "\n{}",
        program.fragment_wgsl
    );
}

/// Not a display node: `IESSpotLightNode.getSpotAttenuation()`, over the whole
/// `main()` of the page's two meshes, the floor with the lights' shadows.
#[test]
fn ies_spot_lights_match_three() {
    let map = || {
        let map = three_rs::Texture::data_r16float(2, 1, &[0, 0]);
        map.set_min_filter(three_rs::textures::MinFilter::Linear);
        map.set_mag_filter(three_rs::textures::TextureFilter::Linear);
        map
    };
    for (receive_shadow, fixture_name) in [
        (false, "webgpu_lights_ies_spotlight_m01_box.wgsl"),
        (true, "webgpu_lights_ies_spotlight_m05_floor.wgsl"),
    ] {
        let ctx = SetupContext {
            lights: (0..4)
                .map(|index| LightDesc {
                    color_node: None,
                    projection: None,
                    probe_grid: None,
                    index,
                    kind: LightKind::Spot,
                    ies_map: Some(IesMap(map())),
                    shadow_map: receive_shadow.then(|| ShadowMap::Filtered {
                        map: ShadowFilterMap::Depth(three_rs::textures::DepthTexture::new()),
                        filter: ShadowFilter::Pcf,
                    }),
                })
                .collect(),
            ..SetupContext::default()
        };
        let material = webgpu_lights_ies_spotlight::material();
        let program = NodeBuilder::new().build(&setup(&material, &ctx, None));
        assert_eq!(
            fingerprint(&program.fragment_wgsl, Region::Body),
            fingerprint(&fixture(fixture_name), Region::Body),
            "{fixture_name}\n{}",
            program.fragment_wgsl
        );
        // The fingerprint drops names and operators: the lookup itself.
        let lookup = |wgsl: &str| {
            let line = wgsl
                .lines()
                .find(|line| line.contains("atan2("))
                .expect("a profile lookup");
            let mut out = String::new();
            let mut chars = line.trim().chars().peekable();
            while let Some(c) = chars.next() {
                out.push(c);
                // The numbering of names is not compared.
                if c.is_alphabetic() {
                    while chars.next_if(char::is_ascii_digit).is_some() {}
                }
            }
            // Three calls a `let` nodeConst, the port nodeVar.
            out.replace("nodeConst", "nodeVar")
        };
        assert_eq!(
            lookup(&program.fragment_wgsl),
            lookup(&fixture(fixture_name)),
            "{fixture_name}"
        );
    }
}

/// `webgpu_lights_ies_spotlight`'s output pass: `renderOutput()` with `renderer.dithering`, over the
/// whole `main()`, and the noise's constants and operators.
#[test]
fn a_dithered_output_matches_three() {
    let framebuffer = three_rs::Texture::render_target(800, 500, wgpu::TextureFormat::Rgba16Float);
    let mut material = three_rs::MeshBasicNodeMaterial::new();
    material.fragment_node = Some(three_rs::materials::output_fragment_node_to(
        &framebuffer,
        three_rs::ToneMapping::None,
        three_rs::ColorSpace::Srgb,
        true,
    ));
    let program = NodeBuilder::new().build(&setup(&material, &SetupContext::default(), None));
    let three = fixture("webgpu_lights_ies_spotlight_m07_output.wgsl");
    assert_eq!(
        fingerprint(&program.fragment_wgsl, Region::Body),
        fingerprint(&three, Region::Body),
        "\n{}",
        program.fragment_wgsl
    );
    let noise = "( ( fract( ( vec3<f32>( dot( vec2<f32>( 171.0, 231.0 ), fragCoord.xy ) ) / \
                 vec3<f32>( 103.0, 71.0, 97.0 ) ) ) - vec3<f32>( 0.5 ) ) / vec3<f32>( 255.0 ) )";
    for wgsl in [&three, &program.fragment_wgsl] {
        assert!(wgsl.contains(noise), "{wgsl}");
        assert!(
            wgsl.contains("output.color = vec4<f32>( min( node"),
            "{wgsl}"
        );
    }
}

/// Not a display node: `alphaMode: MASK` (#230). The gold leaf of
/// `webgpu_loader_gltf_transmission`'s `IridescentDishWithOlives.glb` is the
/// ladder's first `MASK` material, and three's `GLTFLoader` turns its
/// `alphaCutoff` into `material.alphaTest`, which `NodeMaterial`'s
/// `setupDiffuseColor()` compares against as `materialAlphaTest` — a
/// *uniform*, not the literal an `alphaTestNode` would emit. Gated over the
/// diffuse-colour prologue of the material's own `main()`: the base-colour
/// map times the `COLOR_0` vertex colour, the opacity, the discard against
/// the uniform, and the `DiffuseColor.w = 1.0` an opaque material ends on.
#[test]
fn gltf_transmission_gold_leaf_alpha_test_matches_three() {
    let fixture_name = "webgpu_loader_gltf_transmission_m12_gold_leaf.wgsl";
    let gltf = three_rs::loaders::GltfLoader::load(
        three_rs::testing::three_js_dir().join("examples/models/gltf/IridescentDishWithOlives.glb"),
    )
    .expect("IridescentDishWithOlives.glb");
    let node = gltf
        .nodes
        .iter()
        .find(|node| node.borrow().name == "goldLeaf")
        .expect("a goldLeaf node");
    let object = node.borrow();
    let material = object.payload.material().expect("goldLeaf's material");
    assert_eq!(material.alpha_test, 0.5, "alphaCutoff");
    assert!(material.alpha_test_node.is_none(), "no alphaTestNode");

    let ctx = SetupContext {
        // `COLOR_0` is a `VEC4` accessor in this file.
        vertex_color_size: object.payload.geometry().map_or(0, |geometry| {
            geometry
                .get_attribute("color")
                .map_or(0, |color| color.item_size)
        }),
        ..SetupContext::default()
    };
    let program = NodeBuilder::new().build(&setup(material, &ctx, None));
    let three = fixture(fixture_name);
    for which in [
        Region::Statement("DiffuseColor = "),
        Region::Statement("DiffuseColor.w = ( DiffuseColor.w *"),
        Region::Statement("DiffuseColor.w <="),
    ] {
        assert_eq!(
            fingerprint(&program.fragment_wgsl, which),
            fingerprint(&three, which),
            "\n{}",
            program.fragment_wgsl
        );
    }
    // A fingerprint drops names, so it cannot tell the uniform from a
    // variable; these lines can (both sides happen to number the cutoff
    // `nodeUniform4`).
    check_three_lines(
        &program.fragment_wgsl,
        fixture_name,
        &[
            "\tif ( ( DiffuseColor.w <= object.nodeUniform4 ) ) {",
            "\tDiffuseColor.w = 1.0;",
        ],
    );
}

#[test]
fn hash_blur_loop_matches_three() {
    check("hash_blur", Region::Loop);
}

#[test]
fn motion_blur_matches_three() {
    check("motion_blur", Region::Body);
}

#[test]
fn traa_resolve_matches_three() {
    check("traa", Region::Body);
}

#[test]
fn traa_subpixel_correction_matches_three() {
    check_function("traa", "( velocityUV : vec2<f32>", "subpixelCorrection");
}

#[test]
fn traa_clip_aabb_matches_three() {
    check_function(
        "traa",
        "( currentColor : vec4<f32>, historyColor",
        "clipAABB",
    );
}

#[test]
fn taau_seed_matches_three() {
    check("taau_seed", Region::Body);
}

#[test]
fn taau_resolve_matches_three() {
    check("taau_resolve", Region::Body);
}

#[test]
fn taau_clip_aabb_matches_three() {
    check_function(
        "taau_resolve",
        "( currentColor : vec4<f32>, historyColor",
        "clipAABB",
    );
}

#[test]
fn anaglyph_matches_three() {
    check("anaglyph", Region::Body);
}

#[test]
fn parallax_barrier_matches_three() {
    check("parallax_barrier", Region::Body);
}

#[test]
fn lut_3d_matches_three() {
    check("lut_3d", Region::Body);
}

/// `webgpu_color_grading`'s: tone mapped before the table, at an intensity
/// that is a number in the shader.
#[test]
fn lut_3d_after_tone_mapping_matches_three() {
    check("lut_3d_aces", Region::Body);
}

#[test]
fn toon_outline_matches_three() {
    check("toon_outline", Region::Body);
}

#[test]
fn outline_depth_matches_three() {
    check("outline_depth", Region::Body);
}

#[test]
fn outline_prepare_mask_matches_three() {
    check("outline_prepare_mask", Region::Body);
}

#[test]
fn outline_copy_matches_three() {
    check("outline_copy", Region::Body);
}

#[test]
fn outline_edge_detection_matches_three() {
    check("outline_edge_detection", Region::Body);
}

#[test]
fn outline_separable_blur_matches_three() {
    check("outline_separable_blur", Region::Body);
}

#[test]
fn outline_separable_blur2_matches_three() {
    check("outline_separable_blur2", Region::Body);
}

#[test]
fn outline_composite_matches_three() {
    check("outline_composite", Region::Body);
}

#[test]
fn outline_output_matches_three() {
    check("outline_output", Region::Body);
}

/// Not a display node: `webgpu_hdr`'s brush, whose float `colorNode` becomes
/// all four channels of `DiffuseColor`, so the alpha the additive blend scales
/// by is `intensity * a * a`.
#[test]
fn hdr_brush_matches_three() {
    let uniform = |name, value| {
        three_rs::nodes::tsl::uniform_value(three_rs::nodes::Type::F32, vec![value]).set_name(name)
    };
    let material = webgpu_hdr::brush_material(
        uniform("intensity", 4.0),
        uniform("hardness", 0.4),
        uniform("radius", 0.5),
    );
    let program = NodeBuilder::new().build(&setup(&material, &SetupContext::default(), None));
    let ours = fingerprint(&program.fragment_wgsl, Region::Body);
    let three = fingerprint(&fixture("webgpu_hdr_m01_brush.wgsl"), Region::Body);
    assert_eq!(ours, three, "\n{}", program.fragment_wgsl);
}

/// `webgpu_mrt_mask`: what each material writes to `output` and `mask` under
/// the pass's MRT, the merged-tap blur of the mask, and the output the
/// pipeline draws. `output.renderOutput()` in the pass is the alpha clamp
/// between an unpremultiply and a premultiply; in the pipeline it is the
/// renderer's tone mapping and sRGB as well.
#[test]
fn mrt_mask_matches_three() {
    let michelle = {
        let mut material = three_rs::MeshBasicNodeMaterial::standard(
            three_rs::Color::from_hex(0xffffff),
            1.0,
            0.0,
        );
        // The maps Michelle.glb gives her, for the bindings.
        let map = || Some(three_rs::textures::Texture::new(1, 1, Some(vec![255; 4])));
        material.map = map();
        material.metalness_map = map();
        material.roughness_map = map();
        material.normal_map = map();
        material.emissive_map = map();
        material.mrt_node = Some(webgpu_mrt_mask::michelle_mrt());
        material
    };
    let spheres = webgpu_mrt_mask::sphere_materials();
    let ctx = SetupContext {
        lights: vec![LightDesc {
            color_node: None,
            ies_map: None,
            projection: None,
            probe_grid: None,
            index: 0,
            kind: LightKind::Spot,
            shadow_map: None,
        }],
        mrt: Some(three_rs::materials::MrtContext {
            node: Some(webgpu_mrt_mask::scene_mrt()),
            attachments: ["output", "mask"].map(String::from).to_vec(),
            output_types: Vec::new(),
        }),
        ..SetupContext::default()
    };
    // From `Output` on: the lighting above it is graded elsewhere.
    for (material, three, mask) in [
        (
            &spheres[0],
            "webgpu_mrt_mask_m04_masked_sphere.wgsl",
            "output.m1 = Output;",
        ),
        (
            &spheres[1],
            "webgpu_mrt_mask_m03_sphere.wgsl",
            "output.m1 = vec4<f32>( 0.0, 0.0, 0.0, 0.0 );",
        ),
        (
            &michelle,
            "webgpu_mrt_mask_m07_michelle.wgsl",
            "( Output + vec4<f32>( 1.0 ) );",
        ),
    ] {
        let ours = NodeBuilder::new()
            .build(&setup(material, &ctx, None))
            .fragment_wgsl;
        let three = fixture(three);
        let tail = Region::From("Output = max(");
        assert_eq!(
            fingerprint(&ours, tail),
            fingerprint(&three, tail),
            "\n{ours}"
        );
        assert!(
            three.contains(mask) && ours.contains(mask),
            "{mask}\n{ours}"
        );
    }

    let texture =
        || three_rs::textures::Texture::render_target(4, 4, wgpu::TextureFormat::Rgba16Float);
    let blur = three_rs::nodes::display::gaussian_blur(
        &texture(),
        None,
        20,
        three_rs::nodes::display::GaussianBlurOptions::default(),
    );
    let mut pipeline = three_rs::MeshBasicNodeMaterial::new();
    pipeline.fragment_node = Some(webgpu_mrt_mask::output_node(
        three_rs::nodes::tsl::texture_uv(&texture(), three_rs::nodes::tsl::uv()),
        blur.node(),
        three_rs::ToneMapping::Neutral,
    ));
    for (material, three) in [
        (blur.quad_materials()[0], "webgpu_mrt_mask_m09_blur.wgsl"),
        (&pipeline, "webgpu_mrt_mask_m11_output.wgsl"),
    ] {
        let ours = NodeBuilder::new()
            .build(&setup(material, &SetupContext::default(), None))
            .fragment_wgsl;
        assert_eq!(
            fingerprint(&ours, Region::Body),
            fingerprint(&fixture(three), Region::Body),
            "\n{ours}"
        );
    }
}

/// `webgpu_particles_soft`'s smoke, `softParticles()` in a sprite's opacity:
/// the billboarded `positionView`, the multisampled depth of an antialiased
/// canvas, and the exponential fog after them. The vertex stage is compared as
/// well, since the four `range()`s it hashes place the sprites.
#[test]
fn soft_particles_match_three() {
    let texture = three_rs::textures::Texture::new(1, 1, Some(vec![255; 4]));
    let material = webgpu_particles_soft::smoke_material(&texture);
    let fog = three_rs::SceneFog::from(three_rs::FogExp2::new(
        three_rs::Color::from_hex(0x000000),
        0.025,
    ));
    let ctx = SetupContext {
        sprite: true,
        ..SetupContext::default()
    };
    let program = NodeBuilder::new()
        .with_framebuffer_multisampled(true)
        .build(&setup(&material, &ctx, Some(&fog.node())));
    let fragment = fixture("webgpu_particles_soft_m04_smoke.wgsl");
    let vertex = fixture("webgpu_particles_soft_m03_smoke_vertex.wgsl");
    for (ours, three, region) in [
        (&program.fragment_wgsl, &fragment, Region::Body),
        (
            &program.fragment_wgsl,
            &fragment,
            Region::Function("contrastCurve"),
        ),
        (&program.vertex_wgsl, &vertex, Region::Vertex),
    ] {
        assert_eq!(
            fingerprint(ours, region),
            fingerprint(three, region),
            "\n{ours}"
        );
    }
    let depth = "var nodeUniform11 : texture_depth_multisampled_2d;";
    assert!(fragment.contains(depth));
    assert!(program
        .fragment_wgsl
        .contains(" : texture_depth_multisampled_2d;"));

    // Out of a multisampled pass, the same graph reads a single-sampled copy.
    let single = NodeBuilder::new().build(&setup(&material, &ctx, Some(&fog.node())));
    assert!(single.fragment_wgsl.contains(" : texture_depth_2d;"));
}

/// webgpu_postprocessing_3dlut's smoke
/// (`m03`), whose `positionNode` twists and bends the plane by three plain
/// texture samples. Outside the fragment stage three's builder emits them as
/// `textureSampleLevel( …, 0 )`, and so must the port.
#[test]
fn lut_3d_smoke_vertex_matches_three() {
    let material = webgpu_postprocessing_3dlut::smoke_material();
    let program = NodeBuilder::new().build(&setup(&material, &SetupContext::default(), None));
    let ours = fingerprint(&program.vertex_wgsl, Region::Vertex);
    let three = fingerprint(
        &fixture("webgpu_postprocessing_3dlut_m03_smoke_vertex.wgsl"),
        Region::Vertex,
    );
    assert_eq!(
        ours.calls.get("textureSampleLevel"),
        Some(&3),
        "\n{}",
        program.vertex_wgsl
    );
    assert_eq!(ours, three, "\n{}", program.vertex_wgsl);
}

#[test]
fn sss_matches_three() {
    check("sss", Region::Body);
}

/// The page's ground in the scene pass: a Phong floor under a hemisphere
/// light and the shadow-casting directional light, in linear fog, with
/// `builtinShadowContext( sss.r, dirLight )` multiplied into the directional
/// light's colour after its shadow-map factor.
#[test]
fn sss_shadow_context_matches_three() {
    use std::cell::RefCell;
    use std::rc::Rc;
    use three_rs::materials::phong::ShadowMap;
    use three_rs::nodes::display::sss;
    use three_rs::nodes::tsl::screen_uv;
    use three_rs::textures::DepthTexture;
    use three_rs::{Color, Fog, MeshPhongNodeMaterial, PerspectiveCamera, SceneFog};

    let mut material = MeshPhongNodeMaterial::phong(Color::from_hex(0xcbcbcb));
    material.depth_write = false;
    let light = three_rs::DirectionalLight::new(Color::from_hex(0xffffff), 3.0);
    let sss_node = sss(
        &DepthTexture::new(),
        Rc::new(RefCell::new(PerspectiveCamera::new(45.0, 1.0, 0.1, 100.0))),
        &light,
    );
    let ctx = SetupContext {
        lights: vec![
            LightDesc {
                color_node: None,
                index: 0,
                projection: None,
                kind: LightKind::Hemisphere,
                ies_map: None,
                shadow_map: None,
                probe_grid: None,
            },
            LightDesc {
                color_node: None,
                index: 1,
                projection: None,
                kind: LightKind::Directional,
                ies_map: None,
                shadow_map: Some(ShadowMap::Context {
                    map: Box::new(ShadowMap::Planar(DepthTexture::new())),
                    shadow: sss_node.sample(screen_uv()).x(),
                }),
                probe_grid: None,
            },
        ],
        ..SetupContext::default()
    };
    let fog = SceneFog::Linear(Fog::new(Color::from_hex(0xa0a0a0), 10.0, 50.0)).node();
    let program = NodeBuilder::new().build(&setup(&material, &ctx, Some(&fog)));
    let three_wgsl = fixture("webgpu_postprocessing_sss_m10_ground.wgsl");
    let ours = fingerprint(&program.fragment_wgsl, Region::Body);
    let three = fingerprint(&three_wgsl, Region::Body);
    assert_eq!(ours, three, "\n{}", program.fragment_wgsl);
    // Issue #281: each accumulator's zero once, as three has it — not the
    // var's lazy initialiser followed by an explicit zero assign. The
    // fingerprint counts the literals, but this says which line is wrong.
    assert_eq!(
        accumulator_zeros(&program.fragment_wgsl),
        accumulator_zeros(&three_wgsl),
        "\n{}",
        program.fragment_wgsl
    );
    // And each where three has it: the statement right after the zero is
    // the one that first uses the accumulator, as in the dump.
    let after_zero = |wgsl: &str| -> Vec<String> {
        let body = region(wgsl, Region::Body);
        let lines: Vec<&str> = body.lines().map(str::trim).collect();
        lines
            .windows(2)
            .filter(|w| w[0].ends_with("= vec3<f32>( 0.0, 0.0, 0.0 );"))
            .map(|w| {
                let next = w[1].split(" = ").next().unwrap_or("");
                format!("{} -> {}", w[0].split(" = ").next().unwrap_or(""), next)
            })
            .collect()
    };
    let ours = after_zero(&program.fragment_wgsl);
    let ours: Vec<String> = ours.iter().map(|l| without_counter(l)).collect();
    let three: Vec<String> = after_zero(&three_wgsl)
        .iter()
        .map(|l| without_counter(l))
        .collect();
    assert_eq!(ours, three, "\n{}", program.fragment_wgsl);
}

/// `let nodeConst3` / `nodeVar3` with the counter dropped: the two builders
/// number their temps differently.
fn without_counter(line: &str) -> String {
    line.trim_end_matches(|c: char| c.is_ascii_digit())
        .replace("let nodeConst", "nodeVar")
}

/// `LightingContextNode`'s accumulators (and the physical model's own vec3
/// vars), each with how many `name = vec3<f32>( 0.0, 0.0, 0.0 );` lines
/// `main()` has for it — the zero three emits once, where the var is first
/// used.
fn accumulator_zeros(wgsl: &str) -> BTreeMap<&'static str, usize> {
    const NAMES: [&str; 11] = [
        "irradiance",
        "directDiffuse",
        "directSpecular",
        "indirectDiffuse",
        "indirectSpecular",
        "radiance",
        "clearcoatRadiance",
        "clearcoatSpecularDirect",
        "clearcoatSpecularIndirect",
        "sheenSpecularDirect",
        "sheenSpecularIndirect",
    ];
    let body = region(wgsl, Region::Body);
    NAMES
        .iter()
        .map(|name| {
            let zero = format!("{name} = vec3<f32>( 0.0, 0.0, 0.0 );");
            (*name, body.lines().filter(|l| l.trim() == zero).count())
        })
        .filter(|(_, n)| *n > 0)
        .collect()
}

/// Issue #281 across the lit flows: Phong (with an ambient light, with a
/// hemisphere light, with neither), Lambert, Toon, Standard and a clearcoated
/// Physical each zero an accumulator once. The fingerprint gates above only see the Phong ground
/// of `webgpu_postprocessing_sss`; this covers the other branches of
/// `setup_phong` and the physical flow, none of which a fixture isolates.
#[test]
fn lit_accumulators_are_zeroed_once() {
    use three_rs::{Color, MeshPhongNodeMaterial};

    let light = |index, kind| LightDesc {
        color_node: None,
        index,
        projection: None,
        kind,
        ies_map: None,
        shadow_map: None,
        probe_grid: None,
    };
    let scenes = [
        (
            "ambient",
            vec![
                light(0, LightKind::Ambient),
                light(1, LightKind::Directional),
            ],
        ),
        (
            "hemisphere",
            vec![light(0, LightKind::Hemisphere), light(1, LightKind::Point)],
        ),
        (
            "direct only",
            vec![light(0, LightKind::Directional), light(1, LightKind::Spot)],
        ),
        ("no lights", vec![]),
    ];
    let materials = [
        (
            "phong",
            MeshPhongNodeMaterial::phong(Color::from_hex(0xcbcbcb)),
        ),
        (
            "lambert",
            MeshPhongNodeMaterial::lambert(Color::from_hex(0xcbcbcb)),
        ),
        (
            "toon",
            MeshPhongNodeMaterial::toon(Color::from_hex(0xcbcbcb), None),
        ),
        (
            "standard",
            MeshPhongNodeMaterial::standard(Color::from_hex(0xcbcbcb), 0.5, 0.5),
        ),
        ("clearcoat", {
            let mut m = MeshPhongNodeMaterial::physical(Color::from_hex(0xcbcbcb), 0.5, 0.5);
            m.clearcoat = 1.0;
            m
        }),
    ];
    for (material_name, material) in &materials {
        for (scene, lights) in &scenes {
            let ctx = SetupContext {
                lights: lights.clone(),
                ..SetupContext::default()
            };
            let program = NodeBuilder::new().build(&setup(material, &ctx, None));
            let zeros = accumulator_zeros(&program.fragment_wgsl);
            // The physical flow's own zeros are in what is checked.
            if *material_name == "clearcoat" && !lights.is_empty() {
                assert!(zeros.contains_key("clearcoatRadiance"), "{zeros:?}");
                assert!(zeros.contains_key("radiance"), "{zeros:?}");
            }
            assert!(
                zeros.values().all(|n| *n == 1),
                "{material_name}, {scene}: {zeros:?}\n{}",
                program.fragment_wgsl
            );
        }
    }
}

#[test]
fn gtao_matches_three() {
    check("gtao", Region::Body);
}

#[test]
fn gtao_screen_position_from_clip_matches_three() {
    check_named(
        "gtao",
        Region::Function("getScreenPositionFromClip"),
        |three| {
            with_function_named(
                three,
                "( clipPosition : vec4<f32> ) ",
                "getScreenPositionFromClip",
            )
        },
    );
}

#[test]
fn gtao_is_valid_sample_matches_three() {
    let quads = materials::display_quads();
    let quad = quads.iter().find(|quad| quad.label == "gtao").unwrap();
    let flow = setup(&quad.material, &SetupContext::default(), None);
    let ours = NodeBuilder::new().build(&flow).fragment_wgsl;
    let three = with_function_named(
        &fixture(quad.fixture),
        "( uv : vec2<f32>, centerTexel : vec2<f32>, size : vec2<f32> ) -> bool",
        "isValidSample",
    );
    // The comparisons and their operands, which the fingerprint leaves out.
    let body = |wgsl: &str| {
        anonymise(&region(wgsl, Region::Function("isValidSample")))
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
    };
    assert_eq!(body(&ours), body(&three), "\n{ours}");
}

#[test]
fn godrays_matches_three() {
    check("godrays", Region::Body);
}

#[test]
fn bilateral_blur_horizontal_matches_three() {
    check("bilateral_blur_horizontal", Region::Body);
}

#[test]
fn bilateral_blur_vertical_matches_three() {
    check("bilateral_blur_vertical", Region::Body);
}

#[test]
fn depth_aware_blend_matches_three() {
    check("depth_aware_blend", Region::Body);
}

#[test]
fn rtt_matches_three() {
    check("rtt", Region::Body);
}

#[test]
fn lensflare_matches_three() {
    check("lensflare", Region::Body);
}

#[test]
fn lensflare_gaussian_blur_horizontal_matches_three() {
    check("lensflare_gaussian_blur_horizontal", Region::Body);
}

#[test]
fn lensflare_gaussian_blur_vertical_matches_three() {
    check("lensflare_gaussian_blur_vertical", Region::Body);
}

#[test]
fn lensflare_composite_matches_three() {
    check("lensflare_composite", Region::Body);
}

#[test]
fn dof_coc_matches_three() {
    check("dof_coc", Region::Body);
}

#[test]
fn dof_coc_gaussian_horizontal_matches_three() {
    check("dof_coc_gaussian_horizontal", Region::Body);
}

#[test]
fn dof_coc_gaussian_vertical_matches_three() {
    check("dof_coc_gaussian_vertical", Region::Body);
}

#[test]
fn dof_coc_blurred_matches_three() {
    check("dof_coc_blurred", Region::Body);
}

#[test]
fn dof_blur64_matches_three() {
    check("dof_blur64", Region::Body);
}

#[test]
fn dof_blur16_matches_three() {
    check("dof_blur16", Region::Body);
}

#[test]
fn dof_composite_matches_three() {
    check("dof_composite", Region::Body);
}

/// The fragment WGSL the port builds for the display quad `label`.
fn quad_wgsl(label: &str) -> String {
    let quads = materials::display_quads();
    let quad = quads
        .iter()
        .find(|quad| quad.label == label)
        .unwrap_or_else(|| panic!("no display quad {label}"));
    let flow = setup(&quad.material, &SetupContext::default(), None);
    NodeBuilder::new().build(&flow).fragment_wgsl
}

/// What the `dof_*` fingerprints cannot see: member types, swizzles and
/// constructors. The CoC pass's `outputStruct( near, far )` declares two
/// `f32` members, as three's `m04` does, and assigns each from
/// a component of the one `vec2` the `CoC` `Fn` returns.
/// No `dof_*` quad swizzles an already-scalar CoC read a second time.
#[test]
fn dof_coc_writes_two_f32_members() {
    let wgsl = quad_wgsl("dof_coc");
    for member in ["@location( 0 ) m0 : f32,", "@location( 1 ) m1 : f32,"] {
        assert!(wgsl.contains(member), "no `{member}` in\n{wgsl}");
    }
    assert!(!wgsl.contains("vec4<f32>,\n\t@location"), "{wgsl}");
    let body = region(&wgsl, Region::Body);
    let members: Vec<_> = body
        .lines()
        .filter_map(|l| l.trim().strip_prefix("output.m"))
        .collect();
    assert_eq!(members.len(), 2, "{wgsl}");
    let fields = members[0]
        .strip_prefix("0 = ")
        .and_then(|l| l.strip_suffix(".x;"))
        .unwrap_or_else(|| panic!("m0 is not the near field: `{}`\n{wgsl}", members[0]));
    assert_eq!(members[1], format!("1 = {fields}.y;"), "{wgsl}");
    assert!(
        body.contains(&format!("let {fields} = vec2<f32>( ")),
        "{wgsl}"
    );
    for label in [
        "dof_coc",
        "dof_coc_gaussian_horizontal",
        "dof_coc_gaussian_vertical",
        "dof_coc_blurred",
        "dof_blur64",
        "dof_blur16",
        "dof_composite",
    ] {
        let wgsl = quad_wgsl(label);
        assert!(
            !wgsl.contains(".x.x"),
            "{label}: a scalar read swizzled twice\n{wgsl}"
        );
        assert!(
            !wgsl.contains(").x ).x"),
            "{label}: a scalar read swizzled twice\n{wgsl}"
        );
    }
}

/// The composite starts from three's `vec4( 0, 0, 0, 1 )` and mixes the far
/// and then the near field into its `.xyz` (`m10`).
#[test]
fn dof_composite_builds_its_vec4() {
    let wgsl = quad_wgsl("dof_composite");
    let body = region(&wgsl, Region::Body);
    assert!(
        body.contains("vec4<f32>( 0.0, 0.0, 0.0, 1.0 )"),
        "no vec4( 0, 0, 0, 1 ) in the composite\n{wgsl}"
    );
    assert_eq!(body.matches("mix(").count(), 2, "{wgsl}");
    for line in body.lines().filter(|l| l.contains("mix(")) {
        assert_eq!(line.matches(".xyz").count(), 2, "`{line}`\n{wgsl}");
    }
}

#[test]
fn ssr_matches_three() {
    check("ssr", Region::Body);
}

#[test]
fn ssr_copy_matches_three() {
    check("ssr_copy", Region::Body);
}

#[test]
fn ssr_blur_matches_three() {
    check("ssr_blur", Region::Body);
}

/// The stochastic path at the page's `stepExponent = 3`: a GGX sample, the
/// jittered march, the edge fade, and the hit distance in its own attachment.
#[test]
fn ssr_stochastic_matches_three() {
    check("ssr_stochastic", Region::Body);
}

/// The layout functions `SSRNode` and the march it shares with `SSSNode`
/// declare, which r188 names `fnN`.
#[test]
fn ssr_layout_fns_match_three() {
    for (label, parameters, name) in [
        (
            "ssr_stochastic",
            "( uvCoord : vec2<f32>",
            "computeScreenBorderFactor",
        ),
        (
            "ssr_stochastic",
            "( point : vec3<f32>, linePointA",
            "pointToLineDistance",
        ),
        (
            "ssr",
            "( point : vec3<f32>, planePoint",
            "pointPlaneDistance",
        ),
        ("ssr", "( encoded : vec2<f32> )", "unpackOctahedralToNormal"),
    ] {
        check_function(label, parameters, name);
    }
}

/// `tools/dump-pages/ssr_stochastic.html` A: the stochastic path with
/// `binaryRefine`, at the default `stepExponent`.
#[test]
fn ssr_stochastic_refine_matches_three() {
    check("ssr_stochastic_refine", Region::Body);
}

/// B: the mirror path with `reflectNonMetals` — no metalness discard.
#[test]
fn ssr_reflect_non_metals_matches_three() {
    check("ssr_reflect_non_metals", Region::Body);
}

#[test]
fn bloom_high_pass_matches_three() {
    check("bloom_high_pass", Region::Body);
}

#[test]
fn smaa_edges_matches_three() {
    check("smaa_edges", Region::Body);
}

#[test]
fn smaa_weights_matches_three() {
    check("smaa_weights", Region::Body);
}

#[test]
fn smaa_blend_matches_three() {
    check("smaa_blend", Region::Body);
}

#[test]
fn ssgi_matches_three() {
    check("ssgi", Region::Body);
}

/// `nodeVarN` / `nodeConstN` replaced by `_`: the names the two builders
/// pick for themselves, which differ (the port declares a `var` where three
/// writes a `let`).
fn anonymise(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = ["nodeVar", "nodeConst"]
        .iter()
        .filter_map(|prefix| rest.find(prefix))
        .min()
    {
        let before_ok = rest[..at]
            .chars()
            .next_back()
            .is_none_or(|c| !is_ident_char(c));
        let len = rest[at..]
            .find(|c: char| !is_ident_char(c))
            .unwrap_or(rest.len() - at);
        let name = &rest[at..at + len];
        out.push_str(&rest[..at]);
        if before_ok && is_generated_name(name) {
            out.push('_');
        } else {
            out.push_str(name);
        }
        rest = &rest[at + len..];
    }
    out.push_str(rest);
    out
}

/// The lines of a `struct name { … };` block, trimmed.
fn struct_members(wgsl: &str, name: &str) -> Vec<String> {
    let start = wgsl
        .find(&format!("struct {name} {{"))
        .unwrap_or_else(|| panic!("no struct {name}"));
    let block = &wgsl[start..];
    let block = &block[block.find('{').unwrap() + 1..block.find("};").unwrap()];
    block
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .map(|line| line.trim_end_matches(',').to_string())
        .collect()
}

/// What `fingerprint` leaves out, for the SSGI body: the swizzles, the
/// binary and unary operators and the integer literals as multisets, every
/// one-statement `if`/`else` (a lowered `select`) with its condition and both
/// branches in order, and each `.yx` with the expression it swizzles and the
/// blocks it sits in.
#[derive(Debug, PartialEq, Default)]
struct Shapes {
    swizzles: BTreeMap<String, usize>,
    operators: BTreeMap<String, usize>,
    integers: BTreeMap<String, usize>,
    selects: Vec<[String; 3]>,
    yx: Vec<(String, String)>,
}

/// The binary and unary operators three's printer writes between spaces.
const OPERATORS: [&str; 20] = [
    "+", "-", "*", "/", "%", "<", ">", "<=", ">=", "==", "!=", "&&", "||", "&", "|", "^", "<<",
    ">>", "!", "~",
];

fn shapes(wgsl: &str) -> Shapes {
    let text = region(wgsl, Region::Body);
    // The material's tail is not the SSGI node's: three's `Output` is an
    // `f32` (`max( … ).x`) where the port's is the `vec4` every material
    // declares, a known difference (docs/nodes.md §69).
    let lines: Vec<&str> = text
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with("Output ="))
        .collect();
    let mut shapes = Shapes::default();

    for line in &lines {
        let chars: Vec<char> = line.chars().collect();
        let mut i = 0;
        while i < chars.len() {
            let c = chars[i];
            // `.xyz` after a name or a `)`: a swizzle (`object.nodeUniformN`
            // and `output.mN` are member reads, not all-component letters).
            if c == '.' && i > 0 && (is_ident_char(chars[i - 1]) || chars[i - 1] == ')') {
                let start = i + 1;
                let mut end = start;
                while end < chars.len() && is_ident_char(chars[end]) {
                    end += 1;
                }
                let member: String = chars[start..end].iter().collect();
                let swizzle = (1..=4).contains(&member.len())
                    && (member.chars().all(|c| "xyzw".contains(c))
                        || member.chars().all(|c| "rgba".contains(c)));
                if swizzle {
                    *shapes.swizzles.entry(member).or_default() += 1;
                }
                i = end;
                continue;
            }
            // An integer literal: digits not part of a name or a float.
            if c.is_ascii_digit()
                && (i == 0 || !(is_ident_char(chars[i - 1]) || chars[i - 1] == '.'))
            {
                let start = i;
                while i < chars.len() && chars[i].is_ascii_digit() {
                    i += 1;
                }
                if i < chars.len() && chars[i] == 'u' {
                    i += 1;
                }
                let float = i < chars.len() && (chars[i] == '.' || chars[i] == 'e');
                if !float && (i == chars.len() || !is_ident_char(chars[i])) {
                    let literal: String = chars[start..i].iter().collect();
                    *shapes.integers.entry(literal).or_default() += 1;
                }
                continue;
            }
            i += 1;
        }
        // Both builders put a space either side of a binary operator and
        // after the `(` before a unary one.
        for token in line.split(' ') {
            if OPERATORS.contains(&token) {
                *shapes.operators.entry(token.to_string()).or_default() += 1;
            }
        }
    }

    // `if ( c ) {` / `a = x;` / `} else {` / `a = y;` / `}`: three's `If`
    // lowering of a `select`, so swapped branches show.
    for window in lines.windows(5) {
        if window[0].starts_with("if (")
            && window[2] == "} else {"
            && window[4] == "}"
            && window[1].contains(" = ")
            && window[3].contains(" = ")
        {
            let rhs = |line: &str| anonymise(line.split_once(" = ").unwrap().1);
            shapes
                .selects
                .push([anonymise(window[0]), rhs(window[1]), rhs(window[3])]);
        }
    }

    // Each `.yx`: what it swizzles, with a spilled variable (`a = clamp( … );
    // b = a.yx;`) resolved to the expression it holds, and the enclosing
    // block headers, so the swizzle cannot move to the other branch.
    let mut blocks: Vec<String> = Vec::new();
    for (index, line) in lines.iter().enumerate() {
        if line.starts_with('}') {
            blocks.pop();
        }
        if line.ends_with('{') {
            blocks.push(anonymise(line));
        }
        if let Some(rhs) = line
            .strip_suffix(".yx;")
            .and_then(|line| line.split_once(" = "))
            .map(|(_, rhs)| rhs)
        {
            let mut operand = rhs.trim_start_matches("let ").to_string();
            if is_generated_name(&operand) {
                let assignment = format!("{operand} = ");
                let held = lines[..index]
                    .iter()
                    .rev()
                    .find_map(|line| line.trim_start_matches("let ").strip_prefix(&assignment))
                    .unwrap_or_else(|| panic!("{operand} is never assigned"));
                operand = held.trim_end_matches(';').to_string();
            }
            shapes.yx.push((blocks.join(" / "), anonymise(&operand)));
        } else {
            assert!(
                !line.contains(".yx"),
                "a `.yx` inside an expression: {line}"
            );
        }
    }
    shapes
}

/// What [`check`]'s fingerprint does not see in the SSGI body: the
/// `OutputType` members' types, the uniform block's members, swizzles (the
/// horizon pair's `.yx`), operators, integer literals and the order of
/// select branches.
#[test]
fn ssgi_shapes_match_three() {
    let quads = materials::display_quads();
    let quad = quads.iter().find(|quad| quad.label == "ssgi").unwrap();
    let flow = setup(&quad.material, &SetupContext::default(), None);
    let ours = NodeBuilder::new().build(&flow).fragment_wgsl;
    // `anonymise` keeps function names, and `shapes` compares the `.yx`
    // operand whole.
    let three = with_function_named(
        &fixture(quad.fixture),
        "( value : vec2<f32> ",
        "GTAOFastAcos",
    );

    // `outputStruct( result.w, result.xyz )`: an `f32` and a `vec3`, not two
    // `vec4`s as an `mrt()` would make them.
    let members = struct_members(&ours, "OutputType");
    assert_eq!(
        members,
        ["@location( 0 ) m0 : f32", "@location( 1 ) m1 : vec3<f32>"],
        "\n{ours}"
    );
    assert_eq!(members, struct_members(&three, "OutputType"));
    assert_eq!(
        struct_members(&ours, "objectStruct"),
        struct_members(&three, "objectStruct"),
        "the uniform block's members and types"
    );

    let (ours_shapes, three_shapes) = (shapes(&ours), shapes(&three));
    // `directionIsRight.select( frontBackHorizon.yx, frontBackHorizon.xy )`,
    // once per `horizonSampling` call: in the `true` branch of `if ( true )`
    // and of `if ( false )`.
    assert_eq!(three_shapes.yx.len(), 2);
    assert!(three_shapes.yx[0].0.ends_with("if ( true ) {"));
    assert!(three_shapes.yx[1].0.ends_with("if ( false ) {"));
    assert!(three_shapes.yx[0].1.starts_with("clamp( "));
    // Not vacuous: the dump's lowered selects and its integer literals.
    assert_eq!(three_shapes.selects.len(), 17);
    assert_eq!(three_shapes.integers.get("4294967295u"), Some(&2));
    assert_eq!(ours_shapes, three_shapes, "\n{ours}");
}

#[test]
fn ssgi_spatial_offsets_matches_three() {
    // `interleavedGradientNoise` takes a `position : vec2<f32>` too.
    check_named("ssgi", Region::Function("spatialOffsets"), |three| {
        with_function_holding_named(three, "return ( 0.25 *", "spatialOffsets")
    });
}

#[test]
fn ssgi_gtao_fast_acos_matches_three() {
    check_named("ssgi", Region::Function("GTAOFastAcos"), |three| {
        with_function_named(three, "( value : vec2<f32> ", "GTAOFastAcos")
    });
}

#[test]
fn ssgi_history_matches_three() {
    check("ssgi_history", Region::Body);
}

#[test]
fn ssgi_ballpool_denoise_matches_three() {
    for label in [
        "ssgi_ballpool_noisy",
        "ssgi_ballpool_temporal",
        "ssgi_ballpool_final",
    ] {
        check(label, Region::Body);
    }
}

/// The two pages' beauty passes, `m09` and the ball pool's `m15`: a physical
/// material shaded with `builtinIndirectDiffuseContext()`. The two statements
/// gated are the context's node, once, and `indirectDiffuse`, where the
/// scene's irradiance fades by the coverage and the GI comes in.
#[test]
fn ssgi_beauty_matches_three() {
    use three_rs::materials::IndirectDiffuseContext;
    use three_rs::nodes::tsl::{float, screen_uv, texture_uv, vec4_join};

    let texture = || three_rs::Texture::new(2, 2, Some(vec![0; 16]));
    let context = |rgb: three_rs::nodes::NodeRef, a: three_rs::nodes::NodeRef| {
        vec4_join(vec![rgb.mul(float(std::f64::consts::PI)), a.one_minus()])
    };
    let gi = texture_uv(&texture(), screen_uv());
    let ao = texture_uv(&texture(), screen_uv());
    let denoised = texture_uv(&texture(), screen_uv());
    for (node, name) in [
        (
            context(gi.rgb(), ao.x()),
            "webgpu_postprocessing_ssgi_m09_beauty.wgsl",
        ),
        (
            context(denoised.rgb(), denoised.w()),
            "webgpu_postprocessing_ssgi_ballpool_m15_beauty.wgsl",
        ),
    ] {
        let material = three_rs::MeshPhysicalNodeMaterial::physical(
            three_rs::Color::from_hex(0xffffff),
            0.7,
            0.0,
        );
        let ctx = SetupContext {
            lights: vec![LightDesc {
                color_node: None,
                ies_map: None,
                projection: None,
                probe_grid: None,
                index: 0,
                kind: LightKind::Point,
                shadow_map: None,
            }],
            indirect_diffuse: Some(IndirectDiffuseContext { node }),
            ..SetupContext::default()
        };
        let ours = NodeBuilder::new()
            .build(&setup(&material, &ctx, None))
            .fragment_wgsl;
        let three = fixture(name);
        for which in [
            Region::Statement("* vec3<f32>( 3.141592653589793 ) ), ( 1.0 - "),
            Region::Statement(".w ) ) ) + "),
        ] {
            assert_eq!(
                fingerprint(&ours, which),
                fingerprint(&three, which),
                "{name}\n\n{ours}"
            );
        }
    }
}

#[test]
fn ssgi_traa_resolve_matches_three() {
    check("ssgi_traa", Region::Body);
}

/// webgpu_oit `m06`: `mix( vec4( accum.rgb / max( accum.a, 1e-5 ), 1 ),
/// beauty, revealage.r )` under the pipeline's output
/// transform — three taps, two of them through a `mat3x3` uv matrix.
#[test]
fn oit_composite_matches_three() {
    check("oit_composite", Region::Body);
}

/// webgpu_oit's two lights, in scene order: the `HemisphereLight`, then the
/// `DirectionalLight`.
fn oit_lights() -> Vec<LightDesc> {
    [LightKind::Hemisphere, LightKind::Directional]
        .into_iter()
        .enumerate()
        .map(|(index, kind)| LightDesc {
            color_node: None,
            index,
            projection: None,
            kind,
            ies_map: None,
            shadow_map: None,
            probe_grid: None,
        })
        .collect()
}

/// One of webgpu_oit's `MeshStandardMaterial`s, built and fingerprinted
/// over `which` against three's module `fixture_name`.
///
/// The OIT gates take the tail of `main()`, from `outgoingLight` on: the
/// `Output` and the MRT members, which is everything the pass changes. The
/// lighting above it is the ordinary lit standard material, and differs from
/// the dump in the ways `docs/nodes.md` §8 lists (hoisted accumulator zeros,
/// named lighting temps, the indirect-diffuse block's position) — none of
/// them OIT's.
fn check_oit_material(
    material: &three_rs::MeshBasicNodeMaterial,
    mrt: Option<three_rs::materials::MrtContext>,
    fixture_name: &str,
    which: Region,
) -> String {
    let ctx = SetupContext {
        lights: oit_lights(),
        mrt,
        ..SetupContext::default()
    };
    let program = NodeBuilder::new().build(&setup(material, &ctx, None));
    let ours = fingerprint(&program.fragment_wgsl, which);
    let three = fingerprint(&fixture(fixture_name), which);
    assert_eq!(ours, three, "\n{}", program.fragment_wgsl);
    program.fragment_wgsl
}

/// The `revealage` member, line for line from three's `m03` / `m04`: the
/// fingerprint leaves out the output struct and what each member is assigned
/// to, and these two lines are where `getOutputType( 1 )` — `RedFormat` —
/// shows.
const OIT_REVEALAGE_LINES: [&str; 2] = ["\t@location( 1 ) m1 : f32,", "\toutput.m1 = Output.w;"];

/// Each of `lines` is a line of three's `fixture_name`, and of `ours`.
fn check_three_lines(ours: &str, fixture_name: &str, lines: &[&str]) {
    let three = fixture(fixture_name);
    for line in lines {
        assert!(
            three.lines().any(|l| l == *line),
            "{line:?} is not a line of {fixture_name}"
        );
        assert!(
            ours.lines().any(|l| l == *line),
            "{line:?} missing:\n{ours}"
        );
    }
}

/// The material tail the OIT gates compare: see [`check_oit_material`].
const OIT_TAIL: Region = Region::From("outgoingLight =");

/// The OIT pass's MRT over a transparent material, as the renderer hands it
/// to the build: resolved against the pass's own accumulation target, so
/// `accum` (`rgba16float`) is a `vec4` and `revealage` (`r8unorm`) an `f32`
/// by the renderer's attachment → type mapping.
fn oit_mrt() -> three_rs::materials::MrtContext {
    let oit = three_rs::nodes::display::oit_pass(
        std::rc::Rc::new(std::cell::RefCell::new(three_rs::Scene::new())),
        std::rc::Rc::new(std::cell::RefCell::new(three_rs::PerspectiveCamera::new(
            45.0, 1.6, 0.1, 100.0,
        ))),
    );
    let mrt = oit.mrt_context();
    assert_eq!(mrt.attachments, ["OIT / Accumulation", "OIT / Revealage"]);
    assert_eq!(
        mrt.output_types,
        [three_rs::nodes::Type::Vec4, three_rs::nodes::Type::F32]
    );
    mrt
}

fn oit_transparent(color: u32, roughness: f64) -> three_rs::MeshBasicNodeMaterial {
    let mut material =
        three_rs::MeshBasicNodeMaterial::standard(three_rs::Color::from_hex(color), roughness, 0.0);
    material.transparent = true;
    material.opacity = 0.5;
    material
}

/// webgpu_oit `m01`: the knot in the default pass — a plain lit standard
/// material, no MRT (`PassNode._mrt` is null).
#[test]
fn oit_default_pass_matches_three() {
    let knot =
        three_rs::MeshBasicNodeMaterial::standard(three_rs::Color::from_hex(0xffffff), 0.2, 0.0);
    check_oit_material(&knot, None, "webgpu_oit_m01_opaque.wgsl", OIT_TAIL);
}

/// webgpu_oit `m03`: a transparent sphere (or a plane's front half) in the
/// OIT pass — the `accum` / `revealage` MRT with equation (9)'s weight
/// over `positionView.z`.
#[test]
fn oit_accumulate_matches_three() {
    let sphere = oit_transparent(0xffc020, 0.3);
    let ours = check_oit_material(
        &sphere,
        Some(oit_mrt()),
        "webgpu_oit_m03_accumulate.wgsl",
        OIT_TAIL,
    );
    check_three_lines(
        &ours,
        "webgpu_oit_m03_accumulate.wgsl",
        &OIT_REVEALAGE_LINES,
    );
}

/// webgpu_oit `m04`: a `DoubleSide` plane's back half in the OIT pass, whose
/// only difference from `m03` is the flipped geometry normal.
#[test]
fn oit_accumulate_back_side_matches_three() {
    let mut plane = oit_transparent(0xff4030, 0.5);
    plane.side = three_rs::materials::Side::Back;
    for which in [
        OIT_TAIL,
        Region::Statement("( normalViewGeometry * vec3<f32>( -1.0 ) )"),
    ] {
        let ours = check_oit_material(
            &plane,
            Some(oit_mrt()),
            "webgpu_oit_m04_accumulate_back.wgsl",
            which,
        );
        check_three_lines(
            &ours,
            "webgpu_oit_m04_accumulate_back.wgsl",
            &OIT_REVEALAGE_LINES,
        );
    }
}

#[test]
fn retro_barrel_matches_three() {
    check("retro_barrel", Region::Body);
}

#[test]
fn retro_crt_matches_three() {
    check("retro_crt", Region::Body);
}

#[test]
fn bleach_bypass_matches_three() {
    check("bleach_bypass", Region::Body);
}

#[test]
fn sepia_matches_three() {
    check("sepia", Region::Body);
}

#[test]
fn film_matches_three() {
    check("film", Region::Body);
}

#[test]
fn film_no_intensity_matches_three() {
    check("film_no_intensity", Region::Body);
}

#[test]
fn temporal_reproject_seed_matches_three() {
    check("temporal_reproject_seed", Region::Body);
}

#[test]
fn temporal_reproject_resolve_matches_three() {
    check("temporal_reproject_resolve", Region::Body);
}

#[test]
fn temporal_reproject_resolve_specular_matches_three() {
    check("temporal_reproject_resolve_specular", Region::Body);
}

#[test]
fn ssr_denoise_page_grading_matches_three() {
    check("ssr_denoise_page_grading", Region::Body);
}

#[test]
fn ssr_denoise_page_sharpen_matches_three() {
    check("ssr_denoise_page_sharpen", Region::Body);
}

/// `tools/dump-pages/ssr_denoise_floor.html` `m10`, the material of a page
/// three.js removed before r188 (webgpu_postprocessing_ssr_denoise): the dungeon's `Floor_Stone`, a
/// glTF `MeshStandardMaterial` with one ORM texture behind its `aoMap`,
/// `metalnessMap` and `roughnessMap`, drawn into the page's scene pass: the
/// directional light's PCF shadow, the PMREM environment, the `output` /
/// `normal` / `velocity` / `diffuseColor` MRT whose two deferred members read
/// the map-folded metalness and roughness, and the page's lighting patch
/// (`environment_specular` false), whose `vec3( 0 )` stands where `radiance`
/// would in the indirect specular term.
#[test]
fn ssr_denoise_page_floor_matches_three() {
    use three_rs::materials::phong::ShadowMap;
    use three_rs::materials::{environment::Environment, MrtContext};
    use three_rs::nodes::mrt;
    use three_rs::nodes::pmrem_node::PmremEnvironment;
    use three_rs::nodes::tsl::{
        diffuse_color, material_metalness_value, material_roughness_value, normal_view,
        output_property, pack_normal_to_rgb, vec4_join,
    };
    use three_rs::nodes::velocity::velocity;
    use three_rs::textures::DepthTexture;

    let orm = three_rs::Texture::new(2, 2, Some(vec![0; 16]));
    let mut floor =
        three_rs::MeshBasicNodeMaterial::standard(three_rs::Color::from_hex(0xffffff), 0.3, 1.0);
    floor.ao_map = Some(orm.clone());
    floor.metalness_map = Some(orm.clone());
    floor.roughness_map = Some(orm);
    floor.emissive = three_rs::Color::from_hex(0x000000);
    floor.environment_specular = false;
    floor.side = three_rs::materials::Side::Double;

    let mut scene_mrt = mrt(vec![("output", output_property())]);
    scene_mrt.set_deferred("diffuseColor", || {
        vec4_join(vec![diffuse_color().rgb(), material_metalness_value()])
    });
    scene_mrt.set_deferred("normal", || {
        vec4_join(vec![
            pack_normal_to_rgb(normal_view()).rgb(),
            material_roughness_value(),
        ])
    });
    scene_mrt.set("velocity", velocity());
    let environment =
        PmremEnvironment::from_equirectangular(&three_rs::Texture::new(2, 1, Some(vec![0; 8])));
    let ctx = SetupContext {
        lights: vec![LightDesc {
            color_node: None,
            index: 0,
            projection: None,
            kind: LightKind::Directional,
            ies_map: None,
            shadow_map: Some(ShadowMap::Planar(DepthTexture::new())),
            probe_grid: None,
        }],
        mrt: Some(MrtContext {
            node: Some(scene_mrt),
            attachments: ["output", "normal", "velocity", "diffuseColor"]
                .map(String::from)
                .to_vec(),
            output_types: Vec::new(),
        }),
        environment: Some(Environment::Pmrem(environment.handle())),
        ..SetupContext::default()
    };
    let program = NodeBuilder::new().build(&setup(&floor, &ctx, None));
    let three = fixture("ssr_denoise_floor_m10_floor_stone.wgsl");
    // Not the whole body: the port's standard lighting differs from the dump
    // in the ways `docs/nodes.md` §8 lists, none of them this page's. What
    // the page changes is gated: the map-folded metalness and roughness the
    // MRT re-reads, spelled out at each read; the patched indirect specular
    // term; and the tail, `Output` and the four MRT members.
    for which in [
        Region::Statement("Roughness ="),
        Region::Statement("mix( totalScatteringDielectric,"),
        OIT_TAIL,
    ] {
        let ours = fingerprint(&program.fragment_wgsl, which);
        assert_eq!(
            ours,
            fingerprint(&three, which),
            "\n{}",
            program.fragment_wgsl
        );
    }
    // A fingerprint cannot tell `Metalness = nodeVarN` from the product
    // spelled out; these lines can.
    check_three_lines(
        &program.fragment_wgsl,
        "ssr_denoise_floor_m10_floor_stone.wgsl",
        &[
            "\tMetalness = ( object.nodeUniform5 * nodeVar1.z );",
            "\tDiffuseContribution = ( DiffuseColor.xyz * vec3<f32>( ( 1.0 - ( object.nodeUniform5 * nodeVar1.z ) ) ) );",
        ],
    );
}

#[test]
fn temporal_reproject_layout_fns_match_three() {
    for (parameters, name) in [
        (
            "( screenTexel : vec2<i32>, beautySize",
            "beautyTexelFromScreen",
        ),
        ("( history : vec4<f32>, boxMin", "clipToAABB"),
        (
            "( worldPos : vec3<f32>, previousViewMatrix",
            "projectWorldToUV",
        ),
        (
            "( historyUV : vec2<f32>, resolution",
            "reprojectionStretchConfidence",
        ),
        ("( rayOrig : vec3<f32>, rayLength", "reprojectHitPoint"),
    ] {
        check_function("temporal_reproject_resolve_specular", parameters, name);
    }
}

#[test]
fn specular_ggx_reflection_sample_matches_three() {
    check("specular_ggx_reflection_sample", Region::Body);
}

#[test]
fn specular_sample_ggx_vndf_matches_three() {
    check_function(
        "specular_ggx_reflection_sample",
        "( V : vec3<f32>, ax",
        "SampleGGXVNDF",
    );
}

#[test]
fn specular_dominant_factor_matches_three() {
    check("specular_dominant_factor", Region::Body);
    check_function(
        "specular_dominant_factor",
        "( NoV : f32, roughness",
        "getSpecularDominantFactor",
    );
}

#[test]
fn sharpen_rcas_matches_three() {
    check("sharpen_rcas", Region::Body);
}

#[test]
fn sharpen_rcas_denoise_matches_three() {
    check("sharpen_rcas_denoise", Region::Body);
}

#[test]
fn fsr1_easu_matches_three() {
    check("fsr1_easu", Region::Body);
}

#[test]
fn fsr1_rcas_matches_three() {
    check("fsr1_rcas", Region::Body);
}

#[test]
fn recurrent_denoise_diffuse_matches_three() {
    check("recurrent_denoise_diffuse", Region::Body);
}

#[test]
fn recurrent_denoise_specular_matches_three() {
    check("recurrent_denoise_specular", Region::Body);
}

/// The layout functions of the two denoisers, each found in three's module by
/// its parameter list. `getNeighborhoodStats` and `karisTemporalBlend` have no
/// layout since r188 and are part of the two bodies above.
#[test]
fn recurrent_denoise_functions_match_three() {
    for (label, name, parameters) in [
        (
            "recurrent_denoise_specular",
            "lobeNormalFalloff",
            "( roughness : f32, aggressivity",
        ),
        (
            "recurrent_denoise_specular",
            "vogelDisk",
            "( i : f32, radius",
        ),
        (
            "recurrent_denoise_specular",
            "diffuseColorDistance",
            "( a : vec3<f32>, b : vec3<f32>, compressLuma",
        ),
        (
            "recurrent_denoise_specular",
            "computeHitDistFactor",
            "( worldRayLength",
        ),
        (
            "recurrent_denoise_specular",
            "getSpecularDominantDirection",
            "( N : vec3<f32>, V : vec3<f32>, roughness",
        ),
        (
            "recurrent_denoise_specular",
            "getTemporalVarianceFactor",
            "( frameNum : f32",
        ),
        (
            "recurrent_denoise_specular",
            "specularLobeTanHalfAngle",
            "( roughness : f32, percent",
        ),
        (
            "recurrent_denoise_specular",
            "lobeNormalWeight",
            "( viewNormal",
        ),
        (
            "recurrent_denoise_specular",
            "planeDistance",
            "( position : vec3<f32>, nPosition",
        ),
        (
            "recurrent_denoise_specular",
            "noiseRotationMatrix",
            "( r : f32 )",
        ),
        ("recurrent_denoise_diffuse", "mapAo", "( aoVal"),
    ] {
        check_function(label, parameters, name);
    }
}

#[test]
fn denoise_screen_fast_matches_three() {
    for label in [
        "denoise_screen_fast_prepare",
        "denoise_screen_fast_filter",
        "denoise_screen_fast_final",
    ] {
        check(label, Region::Body);
    }
}

#[test]
fn denoise_screen_alpha_matches_three() {
    for label in [
        "denoise_screen_alpha_prepare",
        "denoise_screen_alpha_filter",
        "denoise_screen_alpha_final",
    ] {
        check(label, Region::Body);
    }
}

#[test]
fn denoise_temporal_fast_matches_three() {
    for label in [
        "denoise_temporal_fast_temporal",
        "denoise_temporal_fast_filter",
        "denoise_temporal_fast_final",
    ] {
        check(label, Region::Body);
    }
}

#[test]
fn denoise_temporal_cover_matches_three() {
    for label in [
        "denoise_temporal_cover_temporal",
        "denoise_temporal_cover_filter",
        "denoise_temporal_cover_final",
    ] {
        check(label, Region::Body);
    }
}

#[test]
fn denoise_temporal_alpha_matches_three() {
    for label in [
        "denoise_temporal_alpha_temporal",
        "denoise_temporal_alpha_prepare",
    ] {
        check(label, Region::Body);
    }
}

#[test]
fn denoise_temporal_quality_matches_three() {
    for label in [
        "denoise_temporal_quality_temporal",
        "denoise_temporal_quality_filter",
        "denoise_temporal_quality_final",
    ] {
        check(label, Region::Body);
    }
}

#[test]
fn denoise_texture_quality_matches_three() {
    for label in [
        "denoise_texture_quality_prepare",
        "denoise_texture_quality_filter",
        "denoise_texture_quality_resolve",
    ] {
        check(label, Region::Body);
    }
}

#[test]
fn denoise_texture_fast_matches_three() {
    for label in [
        "denoise_texture_fast_prepare",
        "denoise_texture_fast_filter",
        "denoise_texture_fast_resolve",
    ] {
        check(label, Region::Body);
    }
}

#[test]
fn ssao_matches_three() {
    check("ssao", Region::Body);
}

#[test]
fn ssao_blur_matches_three() {
    check("ssao_blur", Region::Body);
}

/// `webgpu_loader_gltf_iridescence`'s `lamp_iridescence`: a glTF physical
/// material with `KHR_materials_iridescence` (factor 1, IOR 1.8, thickness
/// `[ 485, 515 ]` through the green channel of a map), lit only by the PMREM
/// environment. Compares `evalIridescence` (the `Fn` with a layout whose
/// `Loop` runs `m` from 1 to 2 inclusive), the three `Iridescence*` assigns
/// and the metallic F0's `mix`. It does not compare the whole body: the
/// port's separate indirect-diffuse scattering pair (docs/nodes.md §8) gives
/// the dielectric F0 a second reader, so its `mix` is rebuilt around a temp
/// where three has one shared `mix` (§95.2).
#[test]
fn gltf_iridescence_lamp_matches_three() {
    use three_rs::materials::environment::Environment;
    use three_rs::nodes::pmrem_node::PmremEnvironment;

    let map = three_rs::Texture::new(2, 2, Some(vec![0; 16]));
    let orm = three_rs::Texture::new(2, 2, Some(vec![0; 16]));
    let thickness = three_rs::Texture::new(2, 2, Some(vec![0; 16]));
    let mut material =
        three_rs::MeshBasicNodeMaterial::physical(three_rs::Color::from_hex(0xffffff), 1.0, 1.0);
    material.map = Some(map);
    material.ao_map = Some(orm.clone());
    material.metalness_map = Some(orm.clone());
    material.roughness_map = Some(orm);
    material.ior = 1.5;
    material.iridescence = 1.0;
    material.iridescence_ior = 1.8;
    material.iridescence_thickness_minimum = 485.0;
    material.iridescence_thickness_maximum = 515.0;
    material.iridescence_thickness_map = Some(thickness);

    let environment =
        PmremEnvironment::from_equirectangular(&three_rs::Texture::new(2, 1, Some(vec![0; 8])));
    let ctx = SetupContext {
        environment: Some(Environment::Pmrem(environment.handle())),
        ..SetupContext::default()
    };
    let program = NodeBuilder::new().build(&setup(&material, &ctx, None));
    // The statement below is found by its call of `Schlick_to_F0`.
    let named =
        |wgsl: &str| with_function_named(wgsl, "( f : vec3<f32>, f90 : f32", "Schlick_to_F0");
    let ours = named(&program.fragment_wgsl);
    let three = named(&fixture(
        "webgpu_loader_gltf_iridescence_m14_lamp_iridescence.wgsl",
    ));
    for which in [
        Region::Function("evalIridescence"),
        Region::Statement("Iridescence = "),
        Region::Statement("IridescenceIOR = "),
        Region::Statement("IridescenceThickness = "),
        Region::Statement("mix( DiffuseColor.xyz, Schlick_to_F0("),
    ] {
        assert_eq!(
            fingerprint(&ours, which),
            fingerprint(&three, which),
            "\n{}",
            program.fragment_wgsl
        );
    }
}

/// webgpu_portal's two lights, in scene order: the `PointLight`, then the
/// `HemisphereLight`. A `MeshBasicMaterial` only takes the hemisphere's
/// irradiance; the point light leaves no trace in its module.
fn portal_lights() -> Vec<LightDesc> {
    [LightKind::Point, LightKind::Hemisphere]
        .into_iter()
        .enumerate()
        .map(|(index, kind)| LightDesc {
            color_node: None,
            index,
            projection: None,
            kind,
            ies_map: None,
            shadow_map: None,
            probe_grid: None,
        })
        .collect()
}

/// webgpu_portal's plane: a `MeshBasicMaterial` whose colour is
/// `pass( scenePortal, camera ).context( { getUV: () => screenUV } )` and
/// whose opacity is `uv().distance( .5 ).remapClamp( .3, .5 ).oneMinus()`,
/// `DoubleSide` and transparent, built as one of its two halves.
///
/// Three lights the plane through `BasicLightingModel` (`MeshBasicNodeMaterial
/// .lights` is true), which sums the hemisphere's irradiance into a var
/// nothing reads and leaves `outgoingLight = DiffuseColor.rgb`; the port's
/// Basic path takes that model only for an env map, an AO or a backdrop
/// (`docs/nodes.md` §61.4). So the gates compare the statements the pass
/// and the opacity node own, and the `Output` clamp, not the whole body.
fn check_portal_plane(side: three_rs::materials::Side, fixture_name: &str) {
    use three_rs::nodes::tsl::{distance, float, screen_uv, uv};
    let portal = three_rs::pass(
        std::rc::Rc::new(std::cell::RefCell::new(three_rs::Scene::new())),
        std::rc::Rc::new(std::cell::RefCell::new(three_rs::PerspectiveCamera::new(
            50.0, 1.6, 0.01, 30.0,
        ))),
    );
    let mut material = three_rs::MeshBasicNodeMaterial::new();
    material.color_node = Some(portal.sample(screen_uv()));
    material.opacity_node = Some(
        distance(uv(), float(0.5))
            .remap_clamp(0.3, 0.5, 0.0, 1.0)
            .one_minus(),
    );
    material.side = side;
    material.transparent = true;
    let ctx = SetupContext {
        lights: portal_lights(),
        ..SetupContext::default()
    };
    let program = NodeBuilder::new().build(&setup(&material, &ctx, None));
    for which in [
        Region::Statement("textureSample("),
        Region::Statement("DiffuseColor ="),
        Region::Statement("DiffuseColor.w ="),
        Region::Statement("max( vec4<f32>("),
    ] {
        let ours = fingerprint(&program.fragment_wgsl, which);
        let three = fingerprint(&fixture(fixture_name), which);
        assert_eq!(ours, three, "\n{}", program.fragment_wgsl);
    }
    check_three_lines(
        &program.fragment_wgsl,
        fixture_name,
        &[
            "\tnodeVar0 = textureSample( nodeUniform0, nodeUniform0_sampler, ( fragCoord.xy / render.nodeUniform1 ) );",
            "\tDiffuseColor = nodeVar0;",
        ],
    );
}

/// webgpu_portal `m13`: the plane's front half — the pass tapped at
/// `screenUV` (one `textureSample` at `fragCoord.xy / viewport`, into one
/// var), the radial opacity, and the hemisphere irradiance.
#[test]
fn portal_plane_front_matches_three() {
    check_portal_plane(
        three_rs::materials::Side::Front,
        "webgpu_portal_m13_plane_front.wgsl",
    );
}

/// webgpu_portal `m12`: the plane's back half. Three's only difference from
/// `m13` is the flipped geometry normal, in the lighting block the port's
/// Basic path does not emit; the gated statements are the same.
#[test]
fn portal_plane_back_matches_three() {
    check_portal_plane(
        three_rs::materials::Side::Back,
        "webgpu_portal_m12_plane_back.wgsl",
    );
}

/// A box with one morph target of positions and, where `colors`, of colours
/// on top of a vertex colour.
fn morph_vertex_wgsl(segments: usize, colors: bool, ctx: SetupContext) -> String {
    let mut geometry = three_rs::box_geometry(1.0, 1.0, 1.0, segments, segments, segments);
    let count = geometry.get_attribute("position").unwrap().count();
    let zeros = || three_rs::core::BufferAttribute::new(vec![0f32; count * 3], 3);
    geometry.set_morph_attribute("position", vec![zeros()]);
    let mut material = three_rs::materials::MeshBasicNodeMaterial::new();
    if colors {
        geometry.set_attribute("color", zeros());
        geometry.set_morph_attribute("color", vec![zeros()]);
        material.vertex_colors = true;
    }
    let mut morph = three_rs::nodes::morph::get_entry(&std::rc::Rc::new(geometry)).unwrap();
    // The renderer's `needsPreviousData()`: the pass writes a velocity.
    morph.previous = ctx.mrt.is_some();
    let ctx = SetupContext {
        morph: Some(morph),
        vertex_color_size: if colors { 3 } else { 0 },
        ..ctx
    };
    NodeBuilder::new()
        .build(&setup(&material, &ctx, None))
        .vertex_wgsl
}

/// `webgpu_sandbox`'s morphing box: a colour target beside the position one,
/// and the morphed vertex colour computed in the vertex stage.
#[test]
fn morph_colors_match_three() {
    let ours = morph_vertex_wgsl(8, true, SetupContext::default());
    let three = fixture("webgpu_sandbox_m07_morph.wgsl");
    assert_eq!(
        fingerprint(&ours, Region::Vertex),
        fingerprint(&three, Region::Vertex),
        "\n{ours}"
    );
}

/// `webgpu_morphtargets_face`'s head, the whole vertex stage of a mapped
/// standard material: 52 targets of positions and normals, so two texels a
/// vertex, and the morphed normal feeding `normalViewGeometry`. The names of
/// the attributes three reads quantized and converts are all that differ.
#[test]
fn morph_normals_match_three() {
    use three_rs::core::BufferAttribute;
    use three_rs::textures::{CubeTexture, Image, Texture};

    let texel = || Image {
        width: 1,
        height: 1,
        data: vec![0; 4],
    };
    // More than 2048 vertices: two rows of texels, as the head's 2694 need.
    let mut geometry = three_rs::box_geometry(1.0, 1.0, 1.0, 20, 20, 20);
    let count = geometry.get_attribute("position").unwrap().count();
    let targets = || vec![BufferAttribute::new(vec![0f32; count * 3], 3); 52];
    geometry.set_morph_attribute("position", targets());
    geometry.set_morph_attribute("normal", targets());

    let mut material = three_rs::materials::MeshBasicNodeMaterial::standard(
        three_rs::Color::from_hex(0xffffff),
        1.0,
        0.0,
    );
    material.map = Some(Texture::new(1, 1, None));
    material.side = three_rs::materials::Side::Double;
    let environment =
        three_rs::nodes::pmrem_node::PmremEnvironment::new(&CubeTexture::new(vec![texel(); 6]));
    let ctx = SetupContext {
        morph: three_rs::nodes::morph::get_entry(&std::rc::Rc::new(geometry)),
        environment: Some(three_rs::materials::environment::Environment::Pmrem(
            environment.handle(),
        )),
        ..SetupContext::default()
    };
    let ours = NodeBuilder::new()
        .build(&setup(&material, &ctx, None))
        .vertex_wgsl;
    let three = fixture("webgpu_morphtargets_face_m15_head.wgsl");
    assert_eq!(
        fingerprint(&ours, Region::Vertex),
        fingerprint(&three, Region::Vertex),
        "\n{ours}"
    );
    let head = |wgsl: &str| wgsl.contains("i < 52;") && wgsl.contains("array< vec4<f32>, 52 >");
    assert!(head(&ours) && head(&three), "\n{ours}");
}

/// `webgpu_skinning_instancing`'s Michelles: `skinning( object )` and then
/// `instancedMesh( object )` in one vertex stage, for the position and the
/// normal, and a fragment stage whose colour and metalness are both mixed
/// towards a `range()` of the instance.
#[test]
fn skinned_instances_match_three() {
    use three_rs::nodes::skinning::SkinEntry;
    use three_rs::nodes::tsl::InstanceEntry;

    let ctx = SetupContext {
        skin: Some(SkinEntry { previous: false }),
        // `position`, `normal`, `skinIndex` and `skinWeight`.
        instance: Some(InstanceEntry::new(
            webgpu_skinning_instancing::INSTANCE_COUNT,
            4,
            false,
            false,
        )),
        instanced: true,
        lights: (0..2)
            .map(|index| LightDesc {
                projection: None,
                probe_grid: None,
                ies_map: None,
                color_node: None,
                index,
                kind: LightKind::Point,
                shadow_map: None,
            })
            .collect(),
        ..SetupContext::default()
    };
    let material = webgpu_skinning_instancing::material();
    let ours = NodeBuilder::new().build(&setup(&material, &ctx, None));

    let vertex = &ours.vertex_wgsl;
    let three = fixture("webgpu_skinning_instancing_m00_skin.wgsl");
    // `setupPosition()` alone: past it the port writes `v_positionView` out
    // twice, once for each stage that reads it, where three reads it back.
    let positioned = |wgsl: &str| {
        let main = region(wgsl, Region::Vertex);
        let end = main.find("varyings.").expect("a varying");
        format!("@vertex\n{}\nreturn varyings;", &main[..end])
    };
    assert_eq!(
        fingerprint(&positioned(vertex), Region::Vertex),
        fingerprint(&positioned(&three), Region::Vertex),
        "\n{vertex}"
    );
    // The bones first, the instance second.
    for wgsl in [vertex, &three] {
        let main = region(wgsl, Region::Vertex);
        let skinned = main.rfind("skinWeight").expect("the skinned normal");
        let instanced = main
            .find("vec4<f32>( positionLocal, 1.0 ) ).xyz;")
            .expect("the instanced position");
        assert!(skinned < instanced, "\n{main}");
    }

    let fragment = &ours.fragment_wgsl;
    let three = fixture("webgpu_skinning_instancing_m01_skin.wgsl");
    assert_eq!(
        fingerprint(fragment, Region::Body),
        fingerprint(&three, Region::Body),
        "\n{fragment}"
    );
}

/// The same page's `gaussianBlur()` with the pass's own linear depth as its
/// direction: the depth attachment of a multisampled pass, read with
/// `textureLoad` in both passes of the blur.
#[test]
fn depth_directed_gaussian_blur_matches_three() {
    use std::{cell::RefCell, rc::Rc};
    use three_rs::{pass, PerspectiveCamera, Scene};

    let scene_pass = pass(
        Rc::new(RefCell::new(Scene::new())),
        Rc::new(RefCell::new(PerspectiveCamera::new(50.0, 1.6, 0.01, 40.0))),
    );
    // `PassNode.setup()`: `renderTarget.samples = renderer.samples`, 4 here.
    scene_pass.depth_texture().set_multisample(true);
    let blur = webgpu_skinning_instancing::blur(&scene_pass);
    for (material, name) in blur.quad_materials().into_iter().zip([
        "webgpu_skinning_instancing_m05_gaussian_blur_horizontal.wgsl",
        "webgpu_skinning_instancing_m06_gaussian_blur_vertical.wgsl",
    ]) {
        let mut material = material.clone();
        material.vertex_node = Some(three_rs::materials::quad_vertex_node());
        let ours = NodeBuilder::new()
            .build(&setup(&material, &SetupContext::default(), None))
            .fragment_wgsl;
        assert_eq!(
            fingerprint(&ours, Region::Body),
            fingerprint(&fixture(name), Region::Body),
            "{name}\n{ours}"
        );
    }
}

/// `webgpu_postprocessing_motion_blur`'s morphing boxes: with a `velocity` in
/// the MRT, `positionPrevious` is morphed in the same loop with last frame's
/// base and influences.
#[test]
fn previous_morph_matches_three() {
    let ctx = SetupContext {
        mrt: Some(three_rs::materials::MrtContext {
            node: Some(three_rs::nodes::mrt(vec![
                ("output", three_rs::nodes::tsl::output_property()),
                ("velocity", three_rs::nodes::velocity::velocity()),
            ])),
            attachments: ["output", "velocity"].map(String::from).to_vec(),
            output_types: Vec::new(),
        }),
        ..SetupContext::default()
    };
    let ours = morph_vertex_wgsl(16, false, ctx);
    let three = fixture("webgpu_postprocessing_motion_blur_m09_morph.wgsl");
    assert_eq!(
        fingerprint(&ours, Region::Vertex),
        fingerprint(&three, Region::Vertex),
        "\n{ours}"
    );
}

/// `MeshSSSNodeMaterial` on `webgpu_materials_sss`'s bunny: the light that
/// comes through the object is added to `directDiffuse` before each light's
/// BRDF terms, and the thickness texture is read once for the three lights.
#[test]
fn materials_sss_matches_three() {
    use three_rs::nodes::{tsl, Type};
    use three_rs::Texture;

    let map = Texture::new(1, 1, Some(vec![255; 4]));
    let uniform = |value| tsl::uniform_value(Type::F32, vec![value]);
    let mut material = three_rs::materials::MeshSSSNodeMaterial::physical(
        three_rs::Color::new(1.0, 0.2, 0.2),
        0.3,
        0.0,
    );
    material.thickness_color_node = Some(tsl::texture(&map).mul(tsl::vec3(0.5, 0.3, 0.0)));
    material.thickness_distortion_node = Some(uniform(0.1));
    material.thickness_ambient_node = Some(uniform(0.4));
    material.thickness_attenuation_node = Some(uniform(0.8));
    material.thickness_power_node = Some(uniform(2.0));
    material.thickness_scale_node = Some(uniform(16.0));

    let ctx = SetupContext {
        lights: [
            LightKind::Ambient,
            LightKind::Directional,
            LightKind::Point,
            LightKind::Point,
        ]
        .into_iter()
        .enumerate()
        .map(|(index, kind)| LightDesc {
            color_node: None,
            ies_map: None,
            projection: None,
            probe_grid: None,
            index,
            kind,
            shadow_map: None,
        })
        .collect(),
        ..SetupContext::default()
    };
    let program = NodeBuilder::new().build(&setup(&material, &ctx, None));
    let ours = &program.fragment_wgsl;
    let three = &fixture("materials_sss_fragment.wgsl");

    // A statement's text, generated numbers blanked. The port writes
    // `nodeVarN` where three writes `let nodeConstN`.
    let spelled = |line: &str| -> String {
        let mut out = String::new();
        let mut rest = line;
        while let Some(at) = ["nodeConst", "nodeVar", "nodeUniform", "fn"]
            .iter()
            .filter_map(|name| rest.find(name).map(|at| at + name.len()))
            .min()
        {
            out += &rest[..at];
            rest = rest[at..].trim_start_matches(|c: char| c.is_ascii_digit());
        }
        (out + rest).replace("nodeConst", "nodeVar")
    };

    // Every statement that adds to `directDiffuse`, scattering and BRDF
    // alternating, in order.
    let terms = |wgsl: &str| -> Vec<String> {
        wgsl.lines()
            .filter(|line| line.contains("directDiffuse = ( directDiffuse +"))
            .map(|line| line.trim().to_string())
            .collect()
    };
    let (ours_terms, three_terms) = (terms(ours), terms(three));
    assert_eq!(three_terms.len(), 6);
    assert_eq!(ours_terms.len(), 6, "\n{ours}");
    for (term, (o, t)) in ours_terms.iter().zip(&three_terms).enumerate() {
        assert_eq!(o.contains("pow("), term % 2 == 0, "{o}");
        assert_eq!(t.contains("pow("), term % 2 == 0, "{t}");
        assert_eq!(spelled(o), spelled(t), "\n{o}\n{t}");
    }
    assert_eq!(
        fingerprint(ours, Region::Statement("vec3<f32>( 0.5, 0.3, 0.0 )")),
        fingerprint(three, Region::Statement("vec3<f32>( 0.5, 0.3, 0.0 )")),
        "\n{ours}"
    );
    assert_eq!(ours.matches("textureSample( ").count(), 1, "\n{ours}");
}

/// `webgpu_materials_video`'s cubes: a `MeshPhongMaterial` with a map under one
/// directional light. A `VideoTexture` is an ordinary `texture_2d<f32>` to the
/// shader.
#[test]
fn a_mapped_phong_material_matches_three() {
    let mut material = three_rs::MeshPhongNodeMaterial::phong(three_rs::Color::from_hex(0xffffff));
    material.map = Some(three_rs::Texture::new(1, 1, None));
    let ctx = SetupContext {
        lights: vec![LightDesc {
            color_node: None,
            ies_map: None,
            projection: None,
            probe_grid: None,
            index: 0,
            kind: LightKind::Directional,
            shadow_map: None,
        }],
        ..SetupContext::default()
    };
    let program = NodeBuilder::new().build(&setup(&material, &ctx, None));
    for (ours, name, which) in [
        (&program.vertex_wgsl, "vert", Region::Vertex),
        (&program.fragment_wgsl, "frag", Region::Body),
    ] {
        let three = fixture(&format!("webgpu_materials_video_m00_cube.{name}.wgsl"));
        assert_eq!(
            fingerprint(ours, which),
            fingerprint(&three, which),
            "\n{ours}"
        );
    }
}

/// `webgpu_video_frame`'s plane: a `MeshBasicMaterial` with a map and no
/// lights, the whole of both stages. `webgpu_video_panorama`'s sphere gets the
/// same WGSL byte for byte.
#[test]
fn a_mapped_basic_material_matches_three() {
    let mut material = three_rs::MeshBasicNodeMaterial::new();
    material.map = Some(three_rs::Texture::new(1, 1, None));
    let program = NodeBuilder::new().build(&setup(&material, &SetupContext::default(), None));
    for (ours, name, which) in [
        (&program.vertex_wgsl, "vert", Region::Vertex),
        (&program.fragment_wgsl, "frag", Region::Body),
    ] {
        let three = fixture(&format!("webgpu_video_frame_m00_plane.{name}.wgsl"));
        assert_eq!(
            fingerprint(ours, which),
            fingerprint(&three, which),
            "\n{ours}"
        );
    }
}

/// `webgpu_unwrap`'s texel density view: singular values of the `uv1`
/// gradients over the surface. The colour is three's statement for statement.
/// Past it three runs `BasicLightingModel`, whose sums nothing reads; see
/// `check_portal_plane`.
#[test]
fn the_unwrap_density_material_matches_three() {
    let uniform =
        |value| three_rs::nodes::tsl::uniform_settable(three_rs::nodes::Type::F32, vec![value]).0;
    let mut material = three_rs::MeshBasicNodeMaterial::new();
    material.side = three_rs::materials::Side::Double;
    material.color_node = Some(webgpu_unwrap::density_color(
        &uniform(2048.0),
        &uniform(1.0),
    ));
    let program = NodeBuilder::new().build(&setup(&material, &SetupContext::default(), None));
    assert_eq!(
        fingerprint(&program.vertex_wgsl, Region::Vertex),
        fingerprint(&fixture("webgpu_unwrap_density.vert.wgsl"), Region::Vertex),
        "\n{}",
        program.vertex_wgsl
    );
    // Three keeps a temporary in a `let`, the port in a `var`.
    let three = fixture("webgpu_unwrap_density.frag.wgsl")
        .replace("let nodeConst", "nodeVar")
        .replace("nodeConst", "nodeVar")
        .replace("nodeVarying4", "nodeVarying0");
    let color = |wgsl: &str| -> Vec<String> {
        wgsl.lines()
            .skip_while(|line| line.trim() != "// code")
            .take_while(|line| !line.contains("directDiffuse =") && !line.contains("// result"))
            .map(|line| line.trim().to_string())
            .filter(|line| !line.is_empty())
            .collect()
    };
    let statements = color(&three);
    assert_eq!(statements.len(), 1 + 16 + 3);
    assert_eq!(color(&program.fragment_wgsl), statements);
}

/// webgpu_baking_shadowmap's `ProgressiveLightMap`: the plane that blurs the
/// last light map under the objects (`m00`, `m01`) and the phong material
/// that draws them at their `uv1`, under four shadow-casting directional
/// lights, mixed into the last map (`m04`, `m05`).
#[test]
fn progressive_light_map_matches_three() {
    use three_rs::addons::misc::ProgressiveLightMap;
    use three_rs::materials::phong::ShadowMap;
    use three_rs::textures::DepthTexture;

    let (uv, blur) = ProgressiveLightMap::new(1024).materials();
    let lit = SetupContext {
        lights: (0..4)
            .map(|index| LightDesc {
                color_node: None,
                ies_map: None,
                projection: None,
                probe_grid: None,
                index,
                kind: LightKind::Directional,
                shadow_map: Some(ShadowMap::Planar(DepthTexture::new())),
            })
            .collect(),
        ..SetupContext::default()
    };
    let unlit = SetupContext::default();
    for (material, ctx, vertex, fragment) in [
        (&blur, &unlit, "m00_blur_vertex", "m01_blur"),
        (&uv, &lit, "m04_uv_vertex", "m05_uv"),
    ] {
        let program = NodeBuilder::new().build(&setup(material, ctx, None));
        for (ours, name, region) in [
            (&program.vertex_wgsl, vertex, Region::Vertex),
            (&program.fragment_wgsl, fragment, Region::Body),
        ] {
            let three = fixture(&format!("webgpu_baking_shadowmap_{name}.wgsl"));
            assert_eq!(
                fingerprint(ours, region),
                fingerprint(&three, region),
                "{name}\n{ours}"
            );
        }
    }
}

/// webgpu_baking_shadowmap's scene (`m07`): a phong material with nothing to
/// light it but its `lightMap`, in linear fog.
#[test]
fn light_mapped_phong_matches_three() {
    use three_rs::textures::Texture;
    use three_rs::{Color, Fog, MeshPhongNodeMaterial, SceneFog};

    let mut material = MeshPhongNodeMaterial::phong(Color::from_hex(0xffffff));
    let light_map = Texture::render_target(1024, 1024, wgpu::TextureFormat::Rgba32Float);
    light_map.set_channel(1);
    material.light_map = Some(light_map);
    let fog = SceneFog::Linear(Fog::new(Color::from_hex(0x949494), 1000.0, 3000.0)).node();
    let program = NodeBuilder::new().build(&setup(&material, &SetupContext::default(), Some(&fog)));
    let three = fixture("webgpu_baking_shadowmap_m07_light_mapped.wgsl");
    assert_eq!(
        fingerprint(&program.fragment_wgsl, Region::Body),
        fingerprint(&three, Region::Body),
        "\n{}",
        program.fragment_wgsl
    );
}

/// `MeshMatcapNodeMaterial` on `webgpu_materials_matcap`'s head: the picture
/// is read once, at `matcapUV` of the normal-mapped normal through the
/// texture's matrix, and multiplied into the diffuse colour. The page has no
/// lights and the material asks for none.
#[test]
fn materials_matcap_matches_three() {
    use three_rs::Texture;

    let mut material = three_rs::materials::MeshMatcapNodeMaterial::matcap(
        three_rs::Color::new(1.0, 1.0, 1.0),
        Some(Texture::new(1, 1, Some(vec![255; 4]))),
    );
    material.normal_map = Some(Texture::new(1, 1, Some(vec![255; 4])));
    let program = NodeBuilder::new().build(&setup(&material, &SetupContext::default(), None));
    let ours = &program.fragment_wgsl;
    let three = &fixture("materials_matcap_fragment.wgsl");

    assert_eq!(
        fingerprint(ours, Region::Body),
        fingerprint(three, Region::Body),
        "\n{ours}"
    );
    for statement in ["matcapUV =", "matcapUV, 1.0", "DiffuseColor.xyz * "] {
        assert_eq!(
            fingerprint(ours, Region::Statement(statement)),
            fingerprint(three, Region::Statement(statement)),
            "\n{ours}"
        );
    }
    // The order the multiply has to sit in: after the normal map, before the
    // output.
    let at = |wgsl: &str, text: &str| wgsl.rfind(text).unwrap_or_else(|| panic!("no {text}"));
    for wgsl in [ours, three] {
        assert!(at(wgsl, "normalView =") < at(wgsl, "matcapUV ="));
        assert!(at(wgsl, "matcapUV =") < at(wgsl, "DiffuseColor.x ="));
        assert!(at(wgsl, "DiffuseColor.z =") < at(wgsl, "output.color ="));
    }

    // Without a matcap, `vec3( mix( 0.2, 0.8, uv.y ) )`.
    material.matcap = None;
    let program = NodeBuilder::new().build(&setup(&material, &SetupContext::default(), None));
    let ramp = "vec3<f32>( mix( 0.2, 0.8, matcapUV.y ) )";
    assert!(
        program.fragment_wgsl.contains(ramp),
        "\n{}",
        program.fragment_wgsl
    );
}

/// `webgpu_materials_displacementmap`'s ninja head, the whole vertex stage:
/// the displacement map read at level 0 through its own matrix, scaled, biased
/// and added along the normalized object-space normal, ahead of everything
/// that reads `positionLocal`.
#[test]
fn materials_displacementmap_matches_three() {
    use three_rs::Texture;

    let map = || Some(Texture::new(1, 1, Some(vec![255; 4])));
    let mut material =
        three_rs::MeshBasicNodeMaterial::standard(three_rs::Color::from_hex(0xc1c1c1), 0.4, 1.0);
    material.normal_map = map();
    material.ao_map = map();
    material.displacement_map = map();
    material.side = three_rs::materials::Side::Double;
    let context = SetupContext {
        orthographic: true,
        ..SetupContext::default()
    };
    let program = NodeBuilder::new().build(&setup(&material, &context, None));
    let ours = &program.vertex_wgsl;
    let three = &fixture("materials_displacementmap_vertex.wgsl");
    assert_eq!(
        fingerprint(ours, Region::Vertex),
        fingerprint(three, Region::Vertex),
        "\n{ours}"
    );
    // An orthographic camera looks along one direction everywhere.
    assert!(
        program
            .fragment_wgsl
            .contains("positionViewDirection = vec3<f32>( 0.0, 0.0, 1.0 );"),
        "\n{}",
        program.fragment_wgsl
    );

    // The shadow pass moves the caster the same way.
    let caster = three_rs::materials::shadow_material(&material);
    let program = NodeBuilder::new().build(&setup(&caster, &context, None));
    let displaced = |wgsl: &str| {
        wgsl.lines()
            .find(|line| line.contains("normalize( normalLocal )"))
            .map(str::trim)
            .map(|line| line.split("nodeUniform").count())
    };
    assert!(displaced(three).is_some());
    assert_eq!(displaced(&program.vertex_wgsl), displaced(three));
}

/// `webgpu_materials_lightmap`'s redstone, the whole fragment stage: the
/// `specularMap` scaling the Blinn-Phong lobe, and the `lightMap`, read at the
/// second uv set, added to the irradiance ahead of `indirect()`.
#[test]
fn materials_lightmap_matches_three() {
    use three_rs::Texture;

    let map = || Some(Texture::new(1, 1, Some(vec![255; 4])));
    let mut material = three_rs::MeshBasicNodeMaterial::phong(three_rs::Color::from_hex(0xc1c1c1));
    material.bump_map = map();
    material.specular_map = map();
    material.light_map = map();
    if let Some(light_map) = &material.light_map {
        light_map.set_channel(1);
    }
    let context = SetupContext {
        lights: vec![three_rs::materials::phong::LightDesc {
            color_node: None,
            projection: None,
            probe_grid: None,
            ies_map: None,
            index: 0,
            kind: three_rs::lights::LightKind::Directional,
            shadow_map: None,
        }],
        ..SetupContext::default()
    };
    let program = NodeBuilder::new().build(&setup(&material, &context, None));
    let ours = &program.fragment_wgsl;
    let three = &fixture("materials_lightmap_fragment.wgsl");
    assert_eq!(
        fingerprint(ours, Region::Body),
        fingerprint(three, Region::Body),
        "\n{ours}"
    );
    assert!(
        program.vertex_wgsl.contains("uv1"),
        "\n{}",
        program.vertex_wgsl
    );

    // `BasicLightMapNode`: the baked light in place of the white.
    let mut basic = three_rs::MeshBasicNodeMaterial::new();
    basic.light_map = material.light_map.clone();
    let program = NodeBuilder::new().build(&setup(&basic, &SetupContext::default(), None));
    let ours = &program.fragment_wgsl;
    assert!(
        ours.contains("* vec3<f32>( 0.3183098861837907 )"),
        "\n{ours}"
    );
    assert!(
        !ours.contains("vec4<f32>( 1.0, 1.0, 1.0, 0.0 )"),
        "\n{ours}"
    );
}

/// The lights of `webgpu_skinning_instancing_individual`: the hemisphere, the
/// key light, whose shadow `receives` says the object takes, and the rim.
fn individual_lights(receives: bool) -> Vec<LightDesc> {
    use three_rs::materials::phong::ShadowMap;
    use three_rs::textures::DepthTexture;

    [
        LightKind::Hemisphere,
        LightKind::Directional,
        LightKind::Directional,
    ]
    .into_iter()
    .enumerate()
    .map(|(index, kind)| LightDesc {
        projection: None,
        probe_grid: None,
        ies_map: None,
        color_node: None,
        index,
        kind,
        shadow_map: (index == 1 && receives).then(|| ShadowMap::Planar(DepthTexture::new())),
    })
    .collect()
}

/// `ShadowMaterial` under `ShadowMaskModel`: the key light's shadow factor and
/// nothing of any light's colour or direction, then the mask over the alpha.
#[test]
fn shadow_mask_matches_three() {
    let ctx = SetupContext {
        lights: individual_lights(true),
        ..SetupContext::default()
    };
    let material =
        three_rs::materials::ShadowNodeMaterial::shadow(three_rs::Color::from_hex(0x5d6568), 0.3);
    let ours = NodeBuilder::new()
        .build(&setup(&material, &ctx, None))
        .fragment_wgsl;
    let three = fixture("webgpu_skinning_instancing_individual_m21_shadow_mask.wgsl");
    assert_eq!(
        fingerprint(&ours, Region::Body),
        fingerprint(&three, Region::Body),
        "\n{ours}"
    );
}

/// The same page's crowd: the kernel that skins every vertex of every
/// instance, and the vertex stages that read what it wrote, in the main pass
/// (position and normal) and the shadow pass (position).
#[test]
fn computed_instanced_skinning_matches_three() {
    let crowd = webgpu_skinning_instancing_individual::Crowd::load(&three_rs::Scene::new());

    // A compute `main()` past the count test, delimited as a vertex one is.
    let body = |wgsl: &str| {
        let main = &wgsl[wgsl.find("fn main(").expect("a compute main")..];
        let main = &main[main.find("{ return; }").expect("the count's early return")..];
        format!("@vertex\n// code\n{main}\nreturn varyings;")
    };
    let ours = NodeBuilder::new().build_compute(&crowd.skinning).wgsl;
    let three = fixture("webgpu_skinning_instancing_individual_m13_compute.wgsl");
    assert_eq!(
        fingerprint(&body(&ours), Region::Vertex),
        fingerprint(&body(&three), Region::Vertex),
        "\n{ours}"
    );
    for wgsl in [&ours, &three] {
        assert!(wgsl.contains("Compute Instanced Skinning"), "\n{wgsl}");
        // Every input is read-only; the output alone is written.
        assert_eq!(wgsl.matches("var<storage, read_write>").count(), 1);
        assert_eq!(wgsl.matches("var<storage, read>").count(), 6);
    }

    let mesh = crowd.mesh.borrow();
    let material = mesh.mesh().unwrap().material.as_ref().unwrap();
    for (material, lights, name) in [
        (
            material.clone(),
            individual_lights(false),
            "m16_vertex_body",
        ),
        (
            three_rs::materials::shadow_material(material),
            Vec::new(),
            "m18_vertex_shadow",
        ),
    ] {
        let ctx = SetupContext {
            lights,
            ..SetupContext::default()
        };
        let ours = NodeBuilder::new()
            .build(&setup(&material, &ctx, None))
            .vertex_wgsl;
        let three = fixture(&format!(
            "webgpu_skinning_instancing_individual_{name}.wgsl"
        ));
        assert_eq!(
            fingerprint(&ours, Region::Vertex),
            fingerprint(&three, Region::Vertex),
            "{name}\n{ours}"
        );
    }
}

/// `webgpu_instancing_morph`'s horse, a position and its 15 targets, with the
/// influences of each instance in a row of `texture`.
fn instanced_morph_context(texture: &three_rs::textures::Texture) -> SetupContext {
    use three_rs::core::BufferAttribute;
    use three_rs::nodes::tsl::InstanceEntry;

    let vertices = 796;
    let zeros = || BufferAttribute::new(vec![0f32; vertices * 3], 3);
    let mut geometry = three_rs::core::BufferGeometry::new();
    geometry.set_attribute("position", zeros());
    geometry.set_morph_attribute("position", vec![zeros(); 15]);
    geometry.morph_targets_relative = true;
    let mut morph = three_rs::nodes::morph::get_entry(&std::rc::Rc::new(geometry)).unwrap();
    morph.morph_texture = Some(texture.clone());
    SetupContext {
        morph: Some(morph),
        instance: Some(InstanceEntry::new(1024, 1, true, false)),
        instanced: true,
        instance_color: true,
        geometry_missing_normal: true,
        ..SetupContext::default()
    }
}

/// The two vertex stages `webgpu_instancing_morph`'s horses have, in the scene
/// pass and in the shadow pass: the base influence and each target's read from
/// `morphTexture` at `( column, instanceIndex )`, then the instance matrix.
#[test]
fn instanced_morph_matches_three() {
    let texture = three_rs::textures::Texture::data_r32float(16, 1024, &vec![0.0; 16 * 1024]);
    let ctx = instanced_morph_context(&texture);
    let mut material = three_rs::materials::MeshBasicNodeMaterial::standard(
        three_rs::Color::from_hex(0xffffff),
        1.0,
        0.0,
    );
    material.flat_shading = true;
    let lit = SetupContext {
        lights: vec![LightDesc {
            projection: None,
            probe_grid: None,
            ies_map: None,
            color_node: None,
            index: 0,
            kind: LightKind::Hemisphere,
            shadow_map: None,
        }],
        ..ctx.clone()
    };
    for (material, ctx, name) in [
        (material.clone(), lit, "m00_vertex_horse"),
        (
            three_rs::materials::shadow_material(&material),
            ctx,
            "m02_vertex_shadow",
        ),
    ] {
        let program = NodeBuilder::new().build(&setup(&material, &ctx, None));
        let ours = program.vertex_wgsl;
        let three = fixture(&format!("webgpu_instancing_morph_{name}.wgsl"));
        assert_eq!(
            fingerprint(&ours, Region::Vertex),
            fingerprint(&three, Region::Vertex),
            "{name}\n{ours}"
        );
        if name == "m02_vertex_shadow" {
            // The instance's colour reaches even the black of a caster.
            let three = fixture("webgpu_instancing_morph_m03_fragment_shadow.wgsl");
            assert_eq!(
                fingerprint(&program.fragment_wgsl, Region::Body),
                fingerprint(&three, Region::Body),
                "{}",
                program.fragment_wgsl
            );
        }
    }
}

/// `webgpu_instancing_morph`'s two lit fragment stages. The horses take no
/// shadow: `SunLightNode`'s direction is its position's, with no target. The
/// ground's sun is shadowed by `SunShadowNode`: both cascades of one atlas,
/// far one first, each behind its own depth test and blended over the last.
#[test]
fn sun_light_matches_three() {
    use three_rs::lights::{ShadowFilter, ShadowMapType};
    use three_rs::materials::phong::ShadowMap;
    use three_rs::materials::MeshBasicNodeMaterial;
    use three_rs::textures::DepthTexture;

    let lights = |shadow_map| {
        vec![
            LightDesc {
                projection: None,
                probe_grid: None,
                ies_map: None,
                color_node: None,
                index: 0,
                kind: LightKind::Sun,
                shadow_map,
            },
            LightDesc {
                projection: None,
                probe_grid: None,
                ies_map: None,
                color_node: None,
                index: 1,
                kind: LightKind::Hemisphere,
                shadow_map: None,
            },
        ]
    };
    let fog = three_rs::SceneFog::Linear(three_rs::Fog::new(
        three_rs::Color::from_hex(0x99ddff),
        5000.0,
        10000.0,
    ))
    .node();
    let texture = three_rs::textures::Texture::data_r32float(16, 1024, &vec![0.0; 16 * 1024]);
    let mut horse = MeshBasicNodeMaterial::standard(three_rs::Color::from_hex(0xffffff), 1.0, 0.0);
    horse.flat_shading = true;
    let ground = MeshBasicNodeMaterial::standard(three_rs::Color::from_hex(0x669933), 1.0, 0.0);
    let atlas = ShadowMap::Sun {
        map: DepthTexture::new(),
        filter: ShadowFilter::of(ShadowMapType::Pcf, None),
    };
    for (material, ctx, name) in [
        (
            horse,
            SetupContext {
                lights: lights(None),
                ..instanced_morph_context(&texture)
            },
            "m01_fragment_horse",
        ),
        (
            ground,
            SetupContext {
                lights: lights(Some(atlas)),
                ..SetupContext::default()
            },
            "m05_fragment_ground",
        ),
    ] {
        let ours = NodeBuilder::new()
            .build(&setup(&material, &ctx, Some(&fog)))
            .fragment_wgsl;
        let three = fixture(&format!("webgpu_instancing_morph_{name}.wgsl"));
        // The port's hemisphere light normalises its direction once for the
        // irradiance and once for the radiance; three shares one node.
        let mut expected = fingerprint(&three, Region::Body);
        *expected.calls.get_mut("normalize").unwrap() += 1;
        assert_eq!(fingerprint(&ours, Region::Body), expected, "{name}\n{ours}");
        // The fingerprint has no order: each cascade is read before the next,
        // from the far one's depths to the near one's, and only then mixed.
        let order = |wgsl: &str| {
            let body = region(wgsl, Region::Body);
            let mut at: Vec<(usize, &str)> = ["shadowValue = 1.0", "if (", "smoothstep("]
                .iter()
                .flat_map(|what| body.match_indices(what))
                .collect();
            at.sort();
            at.into_iter()
                .map(|(_, what)| what.to_string())
                .collect::<Vec<_>>()
        };
        assert_eq!(order(&ours), order(&three), "{name}\n{ours}");
    }
}

/// `webgpu_lights_sunlight`'s ground: `SunShadowNode`'s two cascades under the
/// sky's PMREM and the scene's linear fog.
#[test]
fn sun_light_under_an_environment_matches_three() {
    use three_rs::lights::{ShadowFilter, ShadowMapType};
    use three_rs::materials::environment::Environment;
    use three_rs::materials::phong::ShadowMap;
    use three_rs::materials::MeshBasicNodeMaterial;
    use three_rs::textures::DepthTexture;

    let texel = three_rs::textures::Image {
        width: 1,
        height: 1,
        data: vec![255; 4],
    };
    let environment = three_rs::nodes::pmrem_node::PmremEnvironment::new(
        &three_rs::textures::CubeTexture::new(vec![texel; 6]),
    );
    let ctx = SetupContext {
        lights: vec![LightDesc {
            projection: None,
            probe_grid: None,
            ies_map: None,
            color_node: None,
            index: 0,
            kind: LightKind::Sun,
            shadow_map: Some(ShadowMap::Sun {
                map: DepthTexture::new(),
                filter: ShadowFilter::of(ShadowMapType::Pcf, None),
            }),
        }],
        environment: Some(Environment::Pmrem(environment.handle())),
        ..SetupContext::default()
    };
    let fog = three_rs::SceneFog::Linear(three_rs::Fog::new(
        three_rs::Color::from_hex(0xd9a273),
        500.0,
        4000.0,
    ))
    .node();
    let ground = MeshBasicNodeMaterial::standard(three_rs::Color::from_hex(0xa39f8e), 1.0, 0.0);
    let ours = NodeBuilder::new()
        .build(&setup(&ground, &ctx, Some(&fog)))
        .fragment_wgsl;
    let three = fixture("webgpu_lights_sunlight_m15_ground.wgsl");
    assert_eq!(
        fingerprint(&ours, Region::Body),
        fingerprint(&three, Region::Body),
        "\n{ours}"
    );
}

/// The fragment stage of `material` in a scene whose `DynamicLighting` batches
/// the lights of `batched`, `(kind, most)` in the order they were first seen.
fn dynamically_lit(
    material: &three_rs::materials::MeshBasicNodeMaterial,
    lights: Vec<LightDesc>,
    batched: &[(LightKind, usize)],
) -> String {
    use three_rs::addons::lighting::LightDataNode;
    let ctx = SetupContext {
        lights,
        light_data: batched
            .iter()
            .map(|&(kind, max_count)| std::rc::Rc::new(LightDataNode::new(kind, max_count)))
            .collect(),
        ..SetupContext::default()
    };
    NodeBuilder::new()
        .build(&setup(material, &ctx, None))
        .fragment_wgsl
}

/// `webgpu_lights_dynamic`'s meshes: the ambient light's sum and the loop over
/// the point lights.
#[test]
fn dynamic_point_lights_match_three() {
    let material = three_rs::materials::MeshBasicNodeMaterial::standard(
        three_rs::Color::from_hex(0x804020),
        0.5,
        0.5,
    );
    let ours = dynamically_lit(
        &material,
        Vec::new(),
        &[(LightKind::Ambient, 0), (LightKind::Point, 16)],
    );
    let three = fixture("webgpu_lights_dynamic_m03_fragment.wgsl");
    assert_eq!(
        fingerprint(&ours, Region::Body),
        fingerprint(&three, Region::Body),
        "\n{ours}"
    );
    assert_eq!(
        ours.matches("array< vec4<f32>, 16 >").count(),
        3,
        "\n{ours}"
    );
}

/// Each batched kind under each lighting model, against
/// `tools/dump-pages/dynamic_lights.html`: a hemisphere and a spot light after
/// a light with a node of its own, then directional, ambient and point lights.
#[test]
fn dynamic_lights_match_three_in_every_lighting_model() {
    use three_rs::materials::MeshBasicNodeMaterial;
    let color = three_rs::Color::from_hex(0xc0a080);
    let mut physical = MeshBasicNodeMaterial::physical(color, 0.4, 0.0);
    physical.clearcoat = 1.0;
    physical.clearcoat_roughness = 0.2;
    let materials = [
        ("physical", physical, "m03", "m12"),
        (
            "standard",
            MeshBasicNodeMaterial::standard(color, 0.4, 0.5),
            "m05",
            "m14",
        ),
        (
            "toon",
            MeshBasicNodeMaterial::toon(color, None),
            "m07",
            "m16",
        ),
        ("phong", MeshBasicNodeMaterial::phong(color), "m09", "m18"),
        (
            "lambert",
            MeshBasicNodeMaterial::lambert(color),
            "m10",
            "m19",
        ),
    ];
    for (name, material, top, bottom) in &materials {
        let own = LightDesc {
            projection: None,
            probe_grid: None,
            ies_map: None,
            color_node: None,
            index: 0,
            kind: LightKind::Point,
            shadow_map: None,
        };
        let scenes = [
            (
                top,
                vec![own],
                &[(LightKind::Hemisphere, 4), (LightKind::Spot, 16)][..],
            ),
            (
                bottom,
                Vec::new(),
                &[
                    (LightKind::Directional, 3),
                    (LightKind::Ambient, 0),
                    (LightKind::Point, 2),
                ][..],
            ),
        ];
        for (module, lights, batched) in scenes {
            let ours = dynamically_lit(material, lights, batched);
            let mut three = fixture(&format!("dynamic_lights_{module}_{name}.wgsl"));
            // `getGradientIrradiance()`'s `fwidth( coord ) * 0.5` is one
            // variable here and written out at both its uses by three.
            for i in 0..4 {
                three = three.replace(
                    &format!("0.7 + ( fwidth( nodeConst{i} ) * vec2<f32>( 0.5 ) ).x"),
                    "0.7 + fw.x",
                );
            }
            assert_eq!(
                fingerprint(&ours, Region::Body),
                fingerprint(&three, Region::Body),
                "{module} {name}\n{ours}"
            );
        }
    }
}
