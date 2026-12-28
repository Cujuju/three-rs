//! WGSL and LTC-table gates for `RectAreaLight` / `RectAreaLightNode` against
//! three.js 5f610f5 (`PhysicalLightingModel.directRectArea` and
//! `RectAreaLightTexturesLib`, `tests/fixtures/rect_area_light/`):
//!
//! ```sh
//! node tools/dump-webgpu.mjs rect_area_light \
//!   --html tools/dump-pages/rect_area_light.html \
//!   --out target/dumps/rect_area_light
//! ```
//!
//! No GPU is needed: these compare generated WGSL, bound textures, and
//! bit-exact LTC lookup bytes.

use std::collections::HashMap;
use std::process::Command;
use std::rc::Rc;

use three_rs::addons::lights::RectAreaLightTexturesLib;
use three_rs::lights::LightKind;
use three_rs::materials::lighting_model::{
    DirectRectAreaLightData, LightingBuilder, LightingModel,
};
use three_rs::materials::phong::LightDesc;
use three_rs::materials::{setup, MeshBasicNodeMaterial, SetupContext};
use three_rs::math::Color;
use three_rs::nodes::builder::BindingDesc;
use three_rs::nodes::node::TextureSource;
use three_rs::nodes::tsl::texture_with_uv;
use three_rs::nodes::{NodeBuilder, NodeProgram, RectAreaLightNode};
use three_rs::testing::try_three_js_dir;
use three_rs::textures::Texture;

const STANDARD_THREE: &str = include_str!("fixtures/rect_area_light/standard_fragment.wgsl");
const PHYSICAL_CLEARCOAT_THREE: &str =
    include_str!("fixtures/rect_area_light/physical_clearcoat_fragment.wgsl");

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

/// Normalises `fn` body for §8 (`var nodeVarN` vs `let nodeConstN`),
/// matching `tests/nodes_tsl_batch.rs::canonical_codes`: strips bare
/// `var nodeVarN : T;` declarations, strips `let ` on `let nodeConstN =`,
/// and renumbers every `nodeVarN` / `nodeConstN` into one `localN` namespace
/// by first appearance.
fn canonical_fn(wgsl: &str, from: &str, to: &str) -> String {
    let lines: Vec<&str> = wgsl
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .collect();
    let start = lines
        .iter()
        .position(|l| l.starts_with(from))
        .unwrap_or_else(|| panic!("no line starting {from:?} in\n{wgsl}"));
    let end = start
        + lines[start..]
            .iter()
            .position(|l| l.starts_with(to))
            .unwrap_or_else(|| panic!("no line starting {to:?} after {from:?} in\n{wgsl}"));
    let mut body = Vec::new();
    for &line in &lines[start..=end] {
        if line.starts_with("var nodeVar") && !line.contains('=') {
            continue;
        }
        body.push(line.replace("let nodeConst", "nodeConst"));
    }
    let text = body.join("\n");
    let mut seen: HashMap<String, usize> = HashMap::new();
    let mut out = String::with_capacity(text.len());
    let mut rest = text.as_str();
    while !rest.is_empty() {
        let next_match = ["nodeVar", "nodeConst"]
            .into_iter()
            .filter_map(|p| rest.find(p).map(|at| (at, p)))
            .min_by_key(|&(at, _)| at);
        let Some((at, prefix)) = next_match else {
            out.push_str(rest);
            break;
        };
        out.push_str(&rest[..at]);
        let after = &rest[at + prefix.len()..];
        let digits: String = after.chars().take_while(char::is_ascii_digit).collect();
        if digits.is_empty() {
            out.push_str(prefix);
            rest = after;
            continue;
        }
        let key = format!("{prefix}{digits}");
        let next_id = seen.len();
        let n = *seen.entry(key).or_insert(next_id);
        out.push_str(&format!("local{n}"));
        rest = &after[digits.len()..];
    }
    out
}

fn section(wgsl: &str, from: &str, to: &str) -> String {
    let lines: Vec<&str> = wgsl
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .collect();
    let start = lines
        .iter()
        .position(|l| l.starts_with(from))
        .unwrap_or_else(|| panic!("no line starting {from:?} in\n{wgsl}"));
    let end = start
        + lines[start..]
            .iter()
            .position(|l| l.starts_with(to))
            .unwrap_or_else(|| panic!("no line starting {to:?} after {from:?} in\n{wgsl}"));
    let mut text = lines[start..=end].join("\n");
    for prefix in ["nodeUniform", "nodeVar", "nodeConst"] {
        text = renumber(&text, prefix);
    }
    text
}

fn build_with_lights(
    material: &MeshBasicNodeMaterial,
    kinds: &[LightKind],
    float32_filterable: bool,
) -> NodeProgram {
    let ctx = SetupContext {
        lights: kinds
            .iter()
            .enumerate()
            .map(|(index, &kind)| LightDesc {
                index,
                kind,
                spot: Default::default(),
                shadow_map: None,
            })
            .collect(),
        float32_filterable,
        ..SetupContext::default()
    };
    let flow = setup(material, &ctx, None);
    NodeBuilder::new().with_output_components(4).build(&flow)
}

/// Three's `// codes` section for Standard + RectAreaLight contains
/// `LTC_EdgeVectorFormFactor`, `LTC_ClippedSphereFormFactor`, `LTC_Uv` and
/// `LTC_Evaluate`; the port emits the exact same four functions.
#[test]
fn ltc_helper_functions_match_three() {
    let mat = MeshBasicNodeMaterial::standard(Color::from_hex(0xffffff), 0.5, 0.0);
    let program = build_with_lights(&mat, &[LightKind::RectArea], true);

    for fn_header in [
        "fn LTC_EdgeVectorFormFactor (",
        "fn LTC_ClippedSphereFormFactor (",
        "fn LTC_Uv (",
        "fn LTC_Evaluate (",
    ] {
        let ours = canonical_fn(&program.fragment_wgsl, fn_header, "return ");
        let theirs = canonical_fn(STANDARD_THREE, fn_header, "return ");
        assert_eq!(
            ours, theirs,
            "{fn_header} differs from three.js 5f610f5\n--- port ---\n{ours}\n--- three ---\n{theirs}"
        );
    }
}

fn fragment_main(wgsl: &str) -> &str {
    let at = wgsl
        .find("@fragment")
        .unwrap_or_else(|| panic!("no @fragment in\n{wgsl}"));
    &wgsl[at..]
}

/// The last right-hand side assigned to `name` in `main`, with or without
/// `let` (matches `tests/nodes_points_wgsl.rs::definition`, using the last
/// assignment so accumulators pick up their update rather than zero-init).
fn last_definition<'a>(main: &'a str, name: &str) -> &'a str {
    let assignment = format!("{name} = ");
    main.lines()
        .rev()
        .map(str::trim)
        .map(|line| line.strip_prefix("let ").unwrap_or(line))
        .find_map(|line| line.strip_prefix(&assignment))
        .unwrap_or_else(|| panic!("missing definition for `{name}` in:\n{main}"))
        .trim_end_matches(';')
}

/// Byte span of the first `nodeVarN` or `nodeConstN` identifier token in `expr`.
fn first_temporary(expr: &str) -> Option<(usize, usize)> {
    let bytes = expr.as_bytes();
    let is_ident = |b: u8| b.is_ascii_alphanumeric() || b == b'_';
    let mut i = 0;
    while i < bytes.len() {
        if !is_ident(bytes[i]) {
            i += 1;
            continue;
        }
        let start = i;
        while i < bytes.len() && is_ident(bytes[i]) {
            i += 1;
        }
        let word = &expr[start..i];
        let rest = word
            .strip_prefix("nodeVar")
            .or_else(|| word.strip_prefix("nodeConst"));
        if let Some(digits) = rest {
            if !digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit()) {
                return Some((start, i));
            }
        }
    }
    None
}

/// Expand the final assignments to `targets` inside `@fragment fn main`,
/// inlining every `nodeVarN` / `nodeConstN` temporary and renumbering
/// `nodeUniformN` by order of first appearance across all targets together.
fn expand_assignments(wgsl: &str, targets: &[&str]) -> String {
    let main = fragment_main(wgsl);
    let expanded: Vec<String> = targets
        .iter()
        .map(|&target| {
            let mut expr = last_definition(main, target).to_string();
            while let Some((start, end)) = first_temporary(&expr) {
                let rhs = last_definition(main, &expr[start..end]);
                expr.replace_range(start..end, rhs);
            }
            format!("{target} = {expr};")
        })
        .collect();
    renumber(&expanded.join("\n"), "nodeUniform")
}

/// The `directRectArea` expressions (`directSpecular` and `directDiffuse`) on
/// `MeshStandardNodeMaterial` match three.js 5f610f5 verbatim once temporaries
/// are expanded and uniforms renumbered.
#[test]
fn standard_direct_rect_area_matches_three() {
    let mat = MeshBasicNodeMaterial::standard(Color::from_hex(0xffffff), 0.5, 0.0);
    let program = build_with_lights(&mat, &[LightKind::RectArea], true);
    let wgsl = &program.fragment_wgsl;

    let ours = expand_assignments(wgsl, &["directSpecular", "directDiffuse"]);
    let theirs = expand_assignments(STANDARD_THREE, &["directSpecular", "directDiffuse"]);
    assert_eq!(
        ours, theirs,
        "Standard directRectArea expressions differ from three.js 5f610f5\n--- port ---\n{ours}\n--- three ---\n{theirs}"
    );

    // All four per-light uniforms land in `renderStruct` (group 0).
    let render_struct = section(wgsl, "struct renderStruct", "};");
    let three_render = section(STANDARD_THREE, "struct renderStruct", "};");
    assert_eq!(
        render_struct.matches(": vec3<f32>").count(),
        three_render.matches(": vec3<f32>").count(),
        "four vec3 uniforms (color, position, halfWidth, halfHeight) in renderStruct\nport:\n{render_struct}\nthree:\n{three_render}"
    );
    assert_eq!(render_struct.matches(": vec3<f32>").count(), 4);
}

/// `MeshPhysicalNodeMaterial` with `clearcoat > 0` matches three.js 5f610f5
/// verbatim across `directSpecular`, `directDiffuse`, and
/// `clearcoatSpecularDirect` once temporaries are expanded and uniforms
/// renumbered, sharing one pair of LTC texture bindings.
#[test]
fn physical_clearcoat_direct_rect_area_matches_three() {
    let mut mat = MeshBasicNodeMaterial::physical(Color::from_hex(0xffffff), 0.5, 0.0);
    mat.clearcoat = 1.0;
    mat.clearcoat_roughness = 0.1;
    let program = build_with_lights(&mat, &[LightKind::RectArea], true);
    let wgsl = &program.fragment_wgsl;

    let targets = ["directSpecular", "directDiffuse", "clearcoatSpecularDirect"];
    let ours = expand_assignments(wgsl, &targets);
    let theirs = expand_assignments(PHYSICAL_CLEARCOAT_THREE, &targets);
    assert_eq!(
        ours, theirs,
        "Physical+clearcoat directRectArea expressions differ from three.js 5f610f5\n--- port ---\n{ours}\n--- three ---\n{theirs}"
    );

    // Still only 3 bound 2D textures (DFG + LTC_1 + LTC_2), shared with clearcoat.
    assert_eq!(wgsl.matches("texture_2d<f32>").count(), 3, "{wgsl}");
}

/// Multiple `RectAreaLight`s share one pair of LTC texture bindings and
/// accumulate each light separately.
#[test]
fn multiple_rect_area_lights_share_ltc_textures() {
    let mat = MeshBasicNodeMaterial::standard(Color::from_hex(0xffffff), 0.5, 0.0);
    let program = build_with_lights(
        &mat,
        &[
            LightKind::RectArea,
            LightKind::RectArea,
            LightKind::RectArea,
        ],
        true,
    );
    let wgsl = &program.fragment_wgsl;
    assert_eq!(
        wgsl.matches("directSpecular = ( directSpecular +").count(),
        3
    );
    assert_eq!(wgsl.matches("directDiffuse = ( directDiffuse +").count(), 3);
    // DFG LUT + LTC_1 + LTC_2 = 3 textures total, not 1 + 2*3.
    assert_eq!(wgsl.matches("texture_2d<f32>").count(), 3);
    // 3 lights * 4 vec3 uniforms = 12 vec3 fields in renderStruct.
    let render_struct = section(wgsl, "struct renderStruct", "};");
    assert_eq!(render_struct.matches(": vec3<f32>").count(), 12);
}

/// `builder.isAvailable( 'float32Filterable' )` selects `rgba32float` when
/// true and `rgba16float` when false, matching `RectAreaLightNode.js`.
#[test]
fn float32_filterable_selects_float_or_half_ltc_textures() {
    let mat = MeshBasicNodeMaterial::standard(Color::from_hex(0xffffff), 0.5, 0.0);
    let formats = |filterable: bool| -> Vec<wgpu::TextureFormat> {
        let program = build_with_lights(&mat, &[LightKind::RectArea], filterable);
        program
            .groups
            .iter()
            .flatten()
            .filter_map(|b| match b {
                BindingDesc::Texture {
                    source: TextureSource::Texture2D(tex),
                    ..
                } => Some(tex.format()),
                _ => None,
            })
            .collect()
    };

    let f32_formats = formats(true);
    assert_eq!(
        f32_formats
            .iter()
            .filter(|&&f| f == wgpu::TextureFormat::Rgba32Float)
            .count(),
        2,
        "expected two Rgba32Float LTC textures, got {f32_formats:?}"
    );

    let f16_formats = formats(false);
    assert_eq!(
        f16_formats
            .iter()
            .filter(|&&f| f == wgpu::TextureFormat::Rgba16Float)
            .count(),
        2,
        "expected two Rgba16Float LTC textures, got {f16_formats:?}"
    );
}

/// Phong, Lambert, Toon and Shadow do not implement `directRectArea`, so a
/// `RectAreaLight` emits no `LTC_Evaluate` or LTC texture bindings on them.
#[test]
fn non_pbr_materials_ignore_rect_area_light() {
    for mat in [
        MeshBasicNodeMaterial::phong(Color::from_hex(0xffffff)),
        MeshBasicNodeMaterial::lambert(Color::from_hex(0xffffff)),
        MeshBasicNodeMaterial::toon(Color::from_hex(0xffffff), None),
        MeshBasicNodeMaterial::shadow(),
    ] {
        let program = build_with_lights(&mat, &[LightKind::RectArea], true);
        assert!(
            !program.fragment_wgsl.contains("LTC_Evaluate"),
            "{:?} should not evaluate LTC:\n{}",
            mat.kind,
            program.fragment_wgsl
        );
        assert!(
            !program.fragment_wgsl.contains("texture_2d<f32>"),
            "{:?} should not bind LTC textures:\n{}",
            mat.kind,
            program.fragment_wgsl
        );
    }
}

#[derive(Debug)]
struct CustomRectAreaModel;

impl LightingModel for CustomRectAreaModel {
    fn direct_rect_area(&self, data: &DirectRectAreaLightData, builder: &mut LightingBuilder) {
        let sample = texture_with_uv(&data.ltc_1, data.half_width.xy());
        builder.push(
            data.reflected_light
                .direct_diffuse
                .add_assign(data.light_color.clone().mul(sample.xyz())),
        );
    }
}

/// Custom `LightingModel::direct_rect_area` receives the rect area light data
/// and emits its statements into the lighting stack.
#[test]
fn custom_lighting_model_receives_direct_rect_area() {
    let mut mat = MeshBasicNodeMaterial::new();
    mat.lights = true;
    mat.lighting_model = Some(Rc::new(CustomRectAreaModel));
    let program = build_with_lights(&mat, &[LightKind::RectArea], false);
    assert!(
        program
            .fragment_wgsl
            .contains("directDiffuse = ( directDiffuse +"),
        "{}",
        program.fragment_wgsl
    );
    assert_eq!(program.fragment_wgsl.matches("texture_2d<f32>").count(), 1);
}

/// `RectAreaLightNode::set_ltc` installs custom textures and bumps the cache
/// version so cached programs pick them up; then restores the built-in tables.
#[test]
fn set_ltc_swaps_textures_and_bumps_cache_key() {
    let default_lib = RectAreaLightTexturesLib::init();
    let custom_tex = Texture::data_rgba32float(1, 1, &[1.0, 0.0, 0.0, 1.0]);
    let custom_half = Texture::data_rgba16float(1, 1, &[0x3c00, 0, 0, 0x3c00]);
    let custom_lib = RectAreaLightTexturesLib {
        ltc_float_1: custom_tex.clone(),
        ltc_float_2: custom_tex.clone(),
        ltc_half_1: custom_half.clone(),
        ltc_half_2: custom_half,
    };

    RectAreaLightNode::set_ltc(custom_lib);
    let mat = MeshBasicNodeMaterial::standard(Color::from_hex(0xffffff), 0.5, 0.0);
    let program = build_with_lights(&mat, &[LightKind::RectArea], true);
    let bound_ids: Vec<usize> = program
        .groups
        .iter()
        .flatten()
        .filter_map(|b| match b {
            BindingDesc::Texture {
                source: TextureSource::Texture2D(tex),
                ..
            } => Some(tex.id()),
            _ => None,
        })
        .collect();
    assert!(
        bound_ids.contains(&custom_tex.id()),
        "expected custom LTC texture id {} in {bound_ids:?}",
        custom_tex.id()
    );

    // Restore default tables so sibling tests in this process stay clean.
    RectAreaLightNode::set_ltc(default_lib);
}

/// Bit-exact verification of all four LTC lookup textures against three.js's
/// own `examples/jsm/lights/RectAreaLightTexturesLib.js` under Node. Skips
/// only when no three.js checkout or Node is available.
#[test]
fn ltc_tables_are_bit_exact_with_three_js() {
    let Some(vendor) = try_three_js_dir() else {
        eprintln!("skipping bit-exact LTC check: THREE_JS_DIR not available");
        return;
    };
    let lib_path = vendor.join("examples/jsm/lights/RectAreaLightTexturesLib.js");
    if !lib_path.exists() {
        eprintln!(
            "skipping bit-exact LTC check: {} missing",
            lib_path.display()
        );
        return;
    }

    let script = r#"
import { pathToFileURL } from 'node:url';
const mod = await import(pathToFileURL(process.argv[1]).href);
const lib = mod.RectAreaLightTexturesLib.init();
for (const tex of [lib.LTC_FLOAT_1, lib.LTC_FLOAT_2, lib.LTC_HALF_1, lib.LTC_HALF_2]) {
  const d = tex.image.data;
  process.stdout.write(Buffer.from(d.buffer, d.byteOffset, d.byteLength));
}
"#;
    let Ok(output) = Command::new("node")
        .args(["--input-type=module", "-e", script])
        .arg(&lib_path)
        .output()
    else {
        eprintln!("skipping bit-exact LTC check: node not found");
        return;
    };
    assert!(
        output.status.success(),
        "node failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );

    let expected = output.stdout;
    let lib = RectAreaLightTexturesLib::init();
    let mut actual = Vec::with_capacity(expected.len());
    for tex in [
        &lib.ltc_float_1,
        &lib.ltc_float_2,
        &lib.ltc_half_1,
        &lib.ltc_half_2,
    ] {
        actual.extend_from_slice(tex.borrow().data.as_ref().expect("LTC texture bytes"));
    }
    assert_eq!(actual.len(), expected.len());
    assert_eq!(
        actual, expected,
        "LTC lookup textures must be bit-exact with three.js RectAreaLightTexturesLib"
    );
}
