//! The WGSL gate for `ShadowMaterial` / `ShadowNodeMaterial` (`ShadowMaskModel`,
//! issue #18), against three.js' own dumps at 5f610f5 (`tests/fixtures/shadow_material/`,
//! verbatim output of `tools/dump-webgpu.mjs`):
//!
//! ```sh
//! node tools/dump-webgpu.mjs shadow_material \
//!   --html tools/dump-pages/shadow_material.html \
//!   --out target/dumps/shadow_material
//! ```
//!
//! Six cases are gated:
//!
//! - `ShadowDir` (`m00`/`m01`) — one shadow-casting `DirectionalLight` (vertex
//!   and fragment);
//! - `ShadowMulti` (`m05`) — `AmbientLight`, `HemisphereLight`, shadow-casting
//!   `DirectionalLight` / `SpotLight` / `PointLight`, plus a non-shadow
//!   `DirectionalLight` (which emits nothing);
//! - `ShadowFog` (`m07`) — shadow-casting `DirectionalLight` under linear
//!   `scene.fog`;
//! - `ShadowNoCast` (`m09`) — `AmbientLight` + non-shadow `DirectionalLight`;
//! - `ShadowNoReceive` (`m11`) — shadow-casting `DirectionalLight` with
//!   `receive_shadow = false`;
//! - `ShadowNoLights` (`m12`) — no lights in the scene (`setupOutgoingLight()`
//!   returns `vec3( 0 )`, `ShadowMaskModel` is skipped, `DiffuseColor.w` stays
//!   `opacity`).
//!
//! The shadow-pass override of a caster with a `depth_node` (issue #70) is gated
//! the same way against `tests/fixtures/shadow_depth_node/`, dumped from
//! `tools/dump-pages/shadow_depth_node.html`, and that of casters combining
//! `map`, `color_node` and `mask_shadow_node` (issue #85) against
//! `tests/fixtures/shadow_alpha_mask/`, from `shadow_alpha_mask.html`.
//!
//! Within each compared section, [`canonical`] is the only transform between
//! the two texts (`docs/nodes.md` §8): blank lines dropped, three's
//! `let nodeConstN` temps read alongside the port's `nodeVarN` ones, and
//! `nodeUniformN` / `nodeVaryingN` / `nodeVarN` renumbered by first appearance.

use std::collections::HashMap;

use three_rs::lights::LightKind;
use three_rs::materials::phong::{LightDesc, ShadowMap};
use three_rs::materials::{setup, shadow_material, MaterialKind, SetupContext};
use three_rs::math::Color;
use three_rs::nodes::tsl::{float, position_local, position_view, uv, vec3, vec4, vec4_join};
use three_rs::nodes::NodeBuilder;
use three_rs::textures::{CubeDepthTexture, DepthTexture, Texture};
use three_rs::{Fog, MeshBasicNodeMaterial, SceneFog, ShadowNodeMaterial};

const DIR_VERTEX: &str = include_str!("fixtures/shadow_material/m00_vertex_vertex_ShadowDir.wgsl");
const DIR_FRAGMENT: &str =
    include_str!("fixtures/shadow_material/m01_fragment_fragment_ShadowDir.wgsl");
const MULTI_FRAGMENT: &str =
    include_str!("fixtures/shadow_material/m05_fragment_fragment_ShadowMulti.wgsl");
const FOG_FRAGMENT: &str =
    include_str!("fixtures/shadow_material/m07_fragment_fragment_ShadowFog.wgsl");
const NO_CAST_FRAGMENT: &str =
    include_str!("fixtures/shadow_material/m09_fragment_fragment_ShadowNoCast.wgsl");
const NO_RECEIVE_FRAGMENT: &str =
    include_str!("fixtures/shadow_material/m11_fragment_fragment_ShadowNoReceive.wgsl");
const NO_LIGHTS_FRAGMENT: &str =
    include_str!("fixtures/shadow_material/m12_fragment_fragment_ShadowNoLights.wgsl");

const DEPTH_ONLY_FRAGMENT: &str =
    include_str!("fixtures/shadow_depth_node/m03_fragment_fragment_ShadowMaterial.wgsl");
const DEPTH_MASK_FRAGMENT: &str =
    include_str!("fixtures/shadow_depth_node/m11_fragment_fragment_ShadowMaterial.wgsl");

const MAP_COLOR_FRAGMENT: &str =
    include_str!("fixtures/shadow_alpha_mask/m03_fragment_fragment_ShadowMaterial.wgsl");
const MASK_SHADOW_FRAGMENT: &str =
    include_str!("fixtures/shadow_alpha_mask/m11_fragment_fragment_ShadowMaterial.wgsl");
const COMBINED_FRAGMENT: &str =
    include_str!("fixtures/shadow_alpha_mask/m15_fragment_fragment_ShadowMaterial.wgsl");

/// Renumber every `{prefix}N` in `wgsl` by order of first appearance.
fn renumber(wgsl: &str, prefix: &str) -> String {
    let mut seen: HashMap<String, usize> = HashMap::new();
    let mut result = String::with_capacity(wgsl.len());
    let mut rest = wgsl;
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
    result
}

/// Apply `docs/nodes.md` §8 canonicalisation to a sliced section: drop blank
/// lines and `// directives`, collapse three's `NORMAL_` sub-build indirection
/// (`NORMAL_normalView = normalViewGeometry; normalView = NORMAL_normalView;`
/// -> `normalView = normalViewGeometry;`), inline three's single-use
/// `let nodeConstK = <vogel offset>;` ahead of `textureSampleCompare`, map
/// remaining `let nodeConstN =` temps to `nodeVarN =`, and renumber generated
/// identifiers by order of first appearance within the section.
fn canonical(wgsl: &str) -> String {
    let raw: Vec<&str> = wgsl
        .lines()
        .filter(|line| !line.trim().is_empty())
        .filter(|line| *line != "// directives")
        .collect();
    let mut lines: Vec<String> = Vec::with_capacity(raw.len());
    let mut i = 0;
    while i < raw.len() {
        // Three's `subBuild( setupNormal(), 'NORMAL' )`: two lines where the
        // port assigns `normalView = normalViewGeometry;` directly.
        if i + 1 < raw.len()
            && raw[i].trim() == "NORMAL_normalView = normalViewGeometry;"
            && raw[i + 1].trim() == "normalView = NORMAL_normalView;"
        {
            let indent = &raw[i][..raw[i].len() - raw[i].trim_start().len()];
            lines.push(format!("{indent}normalView = normalViewGeometry;"));
            i += 2;
            continue;
        }
        // Three emits each PCF Vogel-disk UV as a single-use `let nodeConstK`
        // right before `textureSampleCompare`; inline it on three's side.
        if i + 1 < raw.len()
            && raw[i].trim_start().starts_with("let nodeConst")
            && raw[i].contains("vogelDiskSample(")
            && raw[i + 1].contains("textureSampleCompare(")
        {
            let (name, expr) = raw[i]
                .trim_start()
                .trim_start_matches("let ")
                .split_once(" = ")
                .unwrap();
            let expr = expr.trim_end_matches(';');
            lines.push(raw[i + 1].replace(name, expr));
            i += 2;
            continue;
        }
        let trimmed = raw[i].trim_start();
        let indent = &raw[i][..raw[i].len() - trimmed.len()];
        let body = trimmed.strip_prefix("let ").unwrap_or(trimmed);
        lines.push(format!("{indent}{body}"));
        i += 1;
    }

    let mut out = lines
        .join("\n")
        // Keep `nodeConst` disjoint from existing `nodeVar` indices before
        // renumbering both into one `nodeVarN` sequence.
        .replace("nodeConst", "nodeVar99900");

    // Longest prefix first: `nodeVarying` must not be renumbered as `nodeVar`.
    for prefix in ["nodeUniform", "nodeVarying", "nodeVar"] {
        out = renumber(&out, prefix);
    }
    out
}

/// The lines of `wgsl` from the first line starting with `from` up to and
/// including the first line after it starting with `to`, then canonicalised.
fn section(wgsl: &str, from: &str, to: &str) -> String {
    let lines: Vec<&str> = wgsl.lines().collect();
    let start = lines
        .iter()
        .position(|l| l.trim_start().starts_with(from))
        .unwrap_or_else(|| panic!("no line starting {from:?} in\n{wgsl}"));
    let end = start
        + lines[start..]
            .iter()
            .position(|l| l.trim_start().starts_with(to))
            .unwrap_or_else(|| panic!("no line starting {to:?} after {from:?} in\n{wgsl}"));
    canonical(&lines[start..=end].join("\n"))
}

/// Undo three's `subBuild( node, 'VERTEX' )` of the position chain (§8).
fn undo_vertex_sub_build(three: &str) -> String {
    let let_line = three
        .lines()
        .find(|l| l.trim_start().starts_with("let VERTEX_nodeConst"))
        .expect("three's projected-position temp");
    let (name, value) = let_line
        .trim_start()
        .trim_start_matches("let ")
        .split_once(" = ")
        .unwrap();
    three
        .lines()
        .filter(|l| *l != let_line)
        .map(|l| l.replace(name, value.trim_end_matches(';')))
        .collect::<Vec<_>>()
        .join("\n")
        .replace("VERTEX_", "")
}

/// Undo three's `let nodeConstN = max( ... ); Output = nodeConstN; output.color = nodeConstN;`
/// (or `nodeVarN = vec4(...); let nodeConstM = nodeVarN; Output = nodeConstM;`)
/// tail when the port writes `Output = ...; output.color = Output;`.
fn normalize_output_tail(wgsl: &str) -> String {
    let lines: Vec<&str> = wgsl.lines().collect();
    let mut out = Vec::with_capacity(lines.len());
    let mut i = 0;
    while i < lines.len() {
        // Collapse `nodeVarK = <expr>; Output = nodeVarK; // result; output.color = nodeVarK;`
        // (and the port's `Output = <expr>; // result; output.color = Output;`)
        // to the same canonical tail.
        if i + 3 < lines.len()
            && lines[i].trim_start().starts_with("nodeVar")
            && lines[i + 1].trim_start().starts_with("Output = nodeVar")
            && lines[i + 2].trim_start() == "// result"
            && lines[i + 3]
                .trim_start()
                .starts_with("output.color = nodeVar")
        {
            let indent = &lines[i][..lines[i].len() - lines[i].trim_start().len()];
            let (var, rhs) = lines[i].trim_start().split_once(" = ").unwrap();
            if lines[i + 1].trim_start() == format!("Output = {var};")
                && lines[i + 3].trim_start() == format!("output.color = {var};")
            {
                out.push(format!("{indent}Output = {rhs}"));
                out.push(lines[i + 2].to_string());
                out.push(format!("{indent}output.color = Output;"));
                i += 4;
                continue;
            }
        }
        out.push(lines[i].to_string());
        i += 1;
    }
    out.join("\n")
}

#[track_caller]
fn assert_same(port: &str, three: &str, what: &str) {
    if port == three {
        return;
    }
    let mut report = String::new();
    for (i, (left, right)) in port.lines().zip(three.lines()).enumerate() {
        if left != right {
            report.push_str(&format!(
                "line {}:\n  port : {left:?}\n  three: {right:?}\n",
                i + 1
            ));
        }
    }
    if port.lines().count() != three.lines().count() {
        report.push_str(&format!(
            "line counts differ: port {} three {}\n",
            port.lines().count(),
            three.lines().count()
        ));
    }
    panic!(
        "{what}: generated WGSL differs from three.js 5f610f5\n{report}\n--- port ---\n{port}\n--- three ---\n{three}\n"
    );
}

fn fragment_flow(wgsl: &str) -> String {
    normalize_output_tail(&section(wgsl, "// flow", "return output;"))
}

fn planar_dir_light(index: usize) -> LightDesc {
    LightDesc {
        index,
        kind: LightKind::Directional,
        spot: Default::default(),
        shadow_map: Some(ShadowMap::Planar(DepthTexture::new())),
    }
}

#[test]
fn shadow_material_defaults_match_three() {
    let mat = ShadowNodeMaterial::shadow();
    assert_eq!(mat.kind, MaterialKind::Shadow);
    assert_eq!(mat.color, Color::new(0.0, 0.0, 0.0));
    assert!(mat.transparent);
    assert_eq!(mat.opacity, 1.0);
    assert!(mat.fog);
    assert!(mat.lights);
    assert_eq!(mat.refraction_ratio, 0.0);
    assert_eq!(mat.blending, three_rs::materials::Blending::Normal);
    assert!(mat.unsupported_fields().is_empty());
}

#[test]
fn directional_shadow_matches_three() {
    let mut mat = ShadowNodeMaterial::shadow();
    mat.opacity = 0.5;
    let ctx = SetupContext {
        lights: vec![planar_dir_light(0)],
        ..SetupContext::default()
    };
    let program = NodeBuilder::new().build(&setup(&mat, &ctx, None));

    assert_same(
        &fragment_flow(&program.fragment_wgsl),
        &fragment_flow(DIR_FRAGMENT),
        "ShadowDir fragment flow",
    );

    let three_v = undo_vertex_sub_build(DIR_VERTEX);
    assert_same(
        &section(&program.vertex_wgsl, "// varyings", "var<private> varyings"),
        &section(&three_v, "// varyings", "var<private> varyings"),
        "ShadowDir varyings",
    );
    assert_same(
        &section(&program.vertex_wgsl, "// flow", "return varyings;"),
        &section(&three_v, "// flow", "return varyings;"),
        "ShadowDir vertex flow",
    );
}

#[test]
fn multi_light_shadow_matches_three() {
    let mut mat = ShadowNodeMaterial::shadow();
    mat.color = Color::from_hex(0x336699);
    mat.opacity = 0.4;
    let ctx = SetupContext {
        lights: vec![
            LightDesc {
                index: 0,
                kind: LightKind::Ambient,
                spot: Default::default(),
                shadow_map: None,
            },
            LightDesc {
                index: 1,
                kind: LightKind::Hemisphere,
                spot: Default::default(),
                shadow_map: None,
            },
            planar_dir_light(2),
            LightDesc {
                index: 3,
                kind: LightKind::Spot,
                spot: Default::default(),
                shadow_map: Some(ShadowMap::Planar(DepthTexture::new())),
            },
            LightDesc {
                index: 4,
                kind: LightKind::Point,
                spot: Default::default(),
                shadow_map: Some(ShadowMap::Cube(CubeDepthTexture::new(512))),
            },
            LightDesc {
                index: 5,
                kind: LightKind::Directional,
                spot: Default::default(),
                shadow_map: None,
            },
        ],
        ..SetupContext::default()
    };
    let program = NodeBuilder::new().build(&setup(&mat, &ctx, None));

    // The directional, spot and point shadow taps each multiply `shadowMask`,
    // while the non-shadow directional light emits nothing at all.
    assert_eq!(
        program
            .fragment_wgsl
            .matches("shadowMask = ( shadowMask * ")
            .count(),
        3,
        "{}",
        program.fragment_wgsl
    );
    assert_eq!(
        MULTI_FRAGMENT
            .matches("shadowMask = ( shadowMask * ")
            .count(),
        3
    );

    // Compare the full ambient + hemisphere + directional + spot portion and
    // the finish tail verbatim; the point-shadow block's `var nodeVar : f32`
    // vs hoisted private var is an existing `PointShadowNode` builder
    // difference (`nodes_shadow_filters`).
    let port_flow = fragment_flow(&program.fragment_wgsl);
    let three_flow = fragment_flow(MULTI_FRAGMENT);
    let prefix_through_second_mask = |flow: &str| {
        let lines: Vec<&str> = flow.lines().collect();
        let mut hits = 0;
        let end = lines
            .iter()
            .position(|l| {
                if l.trim_start().starts_with("shadowMask = ( shadowMask * ") {
                    hits += 1;
                    hits == 2
                } else {
                    false
                }
            })
            .expect("two planar shadowMask multiplies");
        lines[..=end].join("\n")
    };
    assert_same(
        &prefix_through_second_mask(&port_flow),
        &prefix_through_second_mask(&three_flow),
        "ShadowMulti ambient+hemi+dir+spot",
    );

    let tail_start = "directDiffuse = vec3<f32>( 0.0, 0.0, 0.0 );";
    let (_, port_tail) = port_flow.split_once(tail_start).expect("port tail");
    let (_, three_tail) = three_flow.split_once(tail_start).expect("three tail");
    assert_same(port_tail, three_tail, "ShadowMulti finish tail");

    // The point-light cube shadow comparison is present and feeds `shadowMask`.
    assert!(program.fragment_wgsl.contains("texture_depth_cube"));
    assert!(MULTI_FRAGMENT.contains("texture_depth_cube"));
}

#[test]
fn fog_shadow_matches_three() {
    let mut mat = ShadowNodeMaterial::shadow();
    mat.color = Color::from_hex(0x112233);
    mat.opacity = 0.6;
    let ctx = SetupContext {
        lights: vec![planar_dir_light(0)],
        ..SetupContext::default()
    };
    let fog = SceneFog::from(Fog::new(Color::from_hex(0x4080cc), 2.0, 6.0)).node();
    let program = NodeBuilder::new().build(&setup(&mat, &ctx, Some(&fog)));

    // Compare up through the fog mix line (the port assigns the fog result
    // directly into `Output = vec4<f32>( mix( ... ), Output.w );` whereas three
    // routes it through a `toVar()` temp first).
    let port_flow = fragment_flow(&program.fragment_wgsl);
    let three_flow = fragment_flow(FOG_FRAGMENT);
    let split = "Output = max( vec4<f32>( outgoingLight, DiffuseColor.w ), vec4<f32>( 0.0 ) );";
    let (port_head, port_after) = port_flow.split_once(split).expect("port pre-fog");
    let (three_head, three_after) = three_flow.split_once(split).expect("three pre-fog");
    assert_same(port_head, three_head, "ShadowFog pre-fog flow");

    let fog_rhs = |s: &str| {
        s.lines()
            .find(|l| l.contains("mix( Output.xyz,"))
            .expect("fog mix line")
            .split_once(" = ")
            .unwrap()
            .1
            .to_string()
    };
    assert_same(
        &fog_rhs(port_after),
        &fog_rhs(three_after),
        "ShadowFog mix expression",
    );

    // `fog = false` suppresses the fog mix completely.
    mat.fog = false;
    let unfogged = NodeBuilder::new().build(&setup(&mat, &ctx, Some(&fog)));
    assert!(!unfogged.fragment_wgsl.contains("mix( Output.xyz"));
    assert_eq!(
        unfogged.fragment_wgsl,
        NodeBuilder::new()
            .build(&setup(&mat, &ctx, None))
            .fragment_wgsl
    );
}

#[test]
fn non_shadow_lights_match_three() {
    let mut mat = ShadowNodeMaterial::shadow();
    mat.opacity = 0.5;
    let ctx = SetupContext {
        lights: vec![
            LightDesc {
                index: 0,
                kind: LightKind::Ambient,
                spot: Default::default(),
                shadow_map: None,
            },
            LightDesc {
                index: 1,
                kind: LightKind::Directional,
                spot: Default::default(),
                shadow_map: None,
            },
        ],
        ..SetupContext::default()
    };
    let program = NodeBuilder::new().build(&setup(&mat, &ctx, None));

    assert_same(
        &fragment_flow(&program.fragment_wgsl),
        &fragment_flow(NO_CAST_FRAGMENT),
        "ShadowNoCast fragment flow",
    );
}

#[test]
fn receive_shadow_off_matches_three() {
    let mut mat = ShadowNodeMaterial::shadow();
    mat.opacity = 0.5;
    // When `receive_shadow` is false on the receiver, the renderer leaves
    // `shadow_map` as `None` on every `LightDesc`.
    let ctx = SetupContext {
        lights: vec![LightDesc {
            index: 0,
            kind: LightKind::Directional,
            spot: Default::default(),
            shadow_map: None,
        }],
        ..SetupContext::default()
    };
    let program = NodeBuilder::new().build(&setup(&mat, &ctx, None));

    assert_same(
        &fragment_flow(&program.fragment_wgsl),
        &fragment_flow(NO_RECEIVE_FRAGMENT),
        "ShadowNoReceive fragment flow",
    );
}

#[test]
fn no_lights_matches_three() {
    let mut mat = ShadowNodeMaterial::shadow();
    mat.opacity = 0.5;
    let program = NodeBuilder::new().build(&setup(&mat, &SetupContext::default(), None));

    assert_same(
        &fragment_flow(&program.fragment_wgsl),
        &fragment_flow(NO_LIGHTS_FRAGMENT),
        "ShadowNoLights fragment flow",
    );
}

#[test]
fn custom_transmitted_and_context_shadow_maps_narrow_cleanly() {
    let mat = ShadowNodeMaterial::shadow();

    // `ShadowMap::Node` (custom `shadow.shadowNode`): multiplies directly.
    let custom = SetupContext {
        lights: vec![LightDesc {
            index: 0,
            kind: LightKind::Directional,
            spot: Default::default(),
            shadow_map: Some(ShadowMap::Node(float(0.25))),
        }],
        ..SetupContext::default()
    };
    let wgsl = NodeBuilder::new()
        .build(&setup(&mat, &custom, None))
        .fragment_wgsl;
    assert!(
        wgsl.contains("shadowMask = ( shadowMask * 0.25 );"),
        "{wgsl}"
    );

    // `ShadowMap::Transmitted` (`vec3` output): narrows to `f32` via `.x`.
    let transmitted = SetupContext {
        lights: vec![LightDesc {
            index: 0,
            kind: LightKind::Directional,
            spot: Default::default(),
            shadow_map: Some(ShadowMap::Transmitted {
                map: Box::new(ShadowMap::Planar(DepthTexture::new())),
                color: Texture::new(4, 4, None),
            }),
        }],
        ..SetupContext::default()
    };
    let wgsl = NodeBuilder::new()
        .build(&setup(&mat, &transmitted, None))
        .fragment_wgsl;
    assert!(wgsl.contains("shadowMask = ( shadowMask * "), "{wgsl}");
    assert!(wgsl.contains(" ) ).xyz.x;"), "{wgsl}");

    // `ShadowMap::Context` (`builtinShadowContext`): unwraps to the underlying
    // shadow map (`AnalyticLightNode.setupShadow` sets `shadowNode` before
    // `getShadow`).
    let depth = DepthTexture::new();
    let plain = NodeBuilder::new()
        .build(&setup(
            &mat,
            &SetupContext {
                lights: vec![LightDesc {
                    index: 0,
                    kind: LightKind::Directional,
                    spot: Default::default(),
                    shadow_map: Some(ShadowMap::Planar(depth.clone())),
                }],
                ..SetupContext::default()
            },
            None,
        ))
        .fragment_wgsl;
    let with_context = NodeBuilder::new()
        .build(&setup(
            &mat,
            &SetupContext {
                lights: vec![LightDesc {
                    index: 0,
                    kind: LightKind::Directional,
                    spot: Default::default(),
                    shadow_map: Some(ShadowMap::Context {
                        map: Box::new(ShadowMap::Planar(depth)),
                        shadow: float(0.1),
                    }),
                }],
                ..SetupContext::default()
            },
            None,
        ))
        .fragment_wgsl;
    assert_eq!(plain, with_context);
}

/// With `lights = false` three never builds `ShadowMaskModel`: the surface is
/// its own colour at `opacity`, whatever lights the scene has.
#[test]
fn lights_off_skips_the_shadow_mask() {
    let mut mat = ShadowNodeMaterial::shadow();
    mat.lights = false;
    let ctx = SetupContext {
        lights: vec![planar_dir_light(0)],
        ..SetupContext::default()
    };
    let wgsl = NodeBuilder::new()
        .build(&setup(&mat, &ctx, None))
        .fragment_wgsl;
    assert!(!wgsl.contains("shadowMask"), "{wgsl}");
    assert!(wgsl.contains("DiffuseColor.xyz, DiffuseColor.w"), "{wgsl}");
}

/// `Renderer._getShadowNodes()` forwards `depthNode`, which `setupDepth()`
/// writes ahead of the mask's discard.
#[test]
fn shadow_pass_depth_node_matches_three() {
    let mut depth_only = MeshBasicNodeMaterial::new();
    depth_only.depth_node = Some(position_view().z().negate().div(20.0));

    let mut depth_mask = depth_only.clone();
    depth_mask.mask_node = Some(uv().x().greater_than(0.5));
    depth_mask.cast_shadow_node = Some(vec4(0.25, 0.5, 0.75, 1.0));
    depth_mask.cast_shadow_position_node = Some(position_local().add(vec3(1.0, 0.0, 0.0)));

    for (source, three, what) in [
        (&depth_only, DEPTH_ONLY_FRAGMENT, "DepthOnly"),
        (&depth_mask, DEPTH_MASK_FRAGMENT, "DepthMask"),
    ] {
        let flow = setup(&shadow_material(source), &SetupContext::default(), None);
        let port = NodeBuilder::new().build(&flow).fragment_wgsl;
        assert_same(
            &section(&port, "struct OutputStruct", "var<private> output"),
            &section(three, "struct OutputStruct", "var<private> output"),
            &format!("{what} output struct"),
        );
        assert_same(
            &fragment_flow(&port),
            &fragment_flow(three),
            &format!("{what} fragment flow"),
        );
    }
}

/// `Renderer._getShadowNodes()` multiplies the `castShadowNode`'s, the map's
/// and the `colorNode`'s alphas in that order, and masks by
/// `maskShadowNode || maskNode`.
#[test]
fn shadow_pass_alpha_and_mask_match_three() {
    let mut map_color = MeshBasicNodeMaterial::new();
    map_color.map = Some(Texture::new(1, 1, None));
    map_color.alpha_test = 0.5;
    map_color.color_node = Some(vec4_join(vec![
        float(0.25),
        float(0.5),
        float(0.75),
        uv().x(),
    ]));

    let mut mask_shadow_only = MeshBasicNodeMaterial::new();
    mask_shadow_only.mask_shadow_node = Some(uv().y().greater_than(0.25));

    let mut mask_shadow = mask_shadow_only.clone();
    mask_shadow.mask_node = Some(uv().x().greater_than(0.5));

    let mut combined = map_color.clone();
    combined.cast_shadow_node = Some(vec4(0.75, 0.5, 0.25, 0.875));
    combined.mask_node = mask_shadow.mask_node.clone();
    combined.mask_shadow_node = mask_shadow.mask_shadow_node.clone();

    for (source, three, what) in [
        (&map_color, MAP_COLOR_FRAGMENT, "MapColor"),
        (&mask_shadow, MASK_SHADOW_FRAGMENT, "MaskShadow"),
        // three compiles one module for both mask casters.
        (&mask_shadow_only, MASK_SHADOW_FRAGMENT, "MaskShadowOnly"),
        (&combined, COMBINED_FRAGMENT, "Combined"),
    ] {
        let flow = setup(&shadow_material(source), &SetupContext::default(), None);
        let port = NodeBuilder::new().build(&flow).fragment_wgsl;
        assert_same(
            &fragment_flow(&port),
            &fragment_flow(three),
            &format!("{what} fragment flow"),
        );
    }
}
