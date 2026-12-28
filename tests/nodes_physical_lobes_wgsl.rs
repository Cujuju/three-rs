//! WGSL gates for the direct lobes of `PhysicalLightingModel` no example
//! reaches — anisotropic GGX, retroreflection, iridescence under a light — and
//! for the GGX functions called from a graph, against three.js 5f610f5
//! (`tests/fixtures/physical_lobes/`):
//!
//! ```sh
//! node tools/dump-webgpu.mjs physical_lobes \
//!   --html tools/dump-pages/physical_lobes.html \
//!   --out target/dumps/physical_lobes
//! ```
//!
//! The two builders name and place their temporaries differently
//! (`docs/nodes.md` §8), so each output is compared as one expression with
//! every temporary written out. `tests/physical_lobes_frame.rs` compares the
//! page's pixels.

use std::collections::HashMap;

use three_rs::lights::LightKind;
use three_rs::materials::phong::LightDesc;
use three_rs::materials::{setup, MeshBasicNodeMaterial, SetupContext};
use three_rs::math::Color;
use three_rs::nodes::tsl::{
    brdf_ggx, d_ggx, dfg_lut, environment_brdf, float, uv, v_ggx_smith_correlated, vec3, vec3_join,
    vec4_join, BrdfGgx,
};
use three_rs::nodes::{NodeBuilder, NodeRef};

macro_rules! fixture {
    ($name:literal) => {
        include_str!(concat!("fixtures/physical_lobes/", $name, ".wgsl"))
    };
}

fn fragment_main(wgsl: &str) -> &str {
    &wgsl[wgsl.find("@fragment").expect("an @fragment entry")..]
}

/// The last value assigned to `name` in `main`.
fn definition<'a>(main: &'a str, name: &str) -> Option<&'a str> {
    let assignment = format!("{name} = ");
    main.lines()
        .rev()
        .map(|line| line.trim())
        .map(|line| line.strip_prefix("let ").unwrap_or(line))
        .find_map(|line| line.strip_prefix(&assignment))
        .map(|value| value.trim_end_matches(';'))
}

/// Whether `word` is a builder temporary rather than a named property.
fn is_temporary(word: &str) -> bool {
    let numbered = |prefix: &str| {
        word.strip_prefix(prefix)
            .is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
    };
    // three's two `toConst( name )`s; the port leaves both unnamed.
    numbered("nodeVar")
        || numbered("nodeConst")
        || ["dfg", "multiScatteringCompensation"].contains(&word)
}

/// Splits `text` into identifiers and the runs between them.
fn words(text: &str) -> Vec<&str> {
    let is_word = |c: char| c.is_ascii_alphanumeric() || c == '_';
    let mut words = Vec::new();
    let mut start = 0;
    let mut in_word = false;
    for (at, c) in text.char_indices() {
        if is_word(c) != in_word {
            words.push(&text[start..at]);
            start = at;
            in_word = !in_word;
        }
    }
    words.push(&text[start..]);
    words
}

/// `name`'s final value with every temporary replaced by its own definition.
fn expand(main: &str, name: &str) -> String {
    let value = definition(main, name).unwrap_or_else(|| panic!("no `{name}` in\n{main}"));
    words(value)
        .into_iter()
        .map(|word| {
            if is_temporary(word) {
                expand(main, word)
            } else {
                word.to_string()
            }
        })
        .collect()
}

/// Numbers uniforms and varyings by first appearance: which slot each takes
/// depends on what else the program binds.
fn renumber(text: &str) -> String {
    let mut seen: HashMap<String, String> = HashMap::new();
    words(text)
        .into_iter()
        .map(|word| {
            let Some(prefix) = ["nodeUniform", "nodeVarying"]
                .into_iter()
                .find(|prefix| word.starts_with(prefix))
            else {
                return word.to_string();
            };
            let next = format!("{prefix}_{}", seen.len());
            let base = word.trim_end_matches("_sampler");
            let name = seen.entry(base.to_string()).or_insert(next);
            format!("{name}{}", &word[base.len()..])
        })
        .collect()
}

/// Asserts that every one of `outputs` is the same expression in both.
fn assert_outputs(ours: &str, theirs: &str, outputs: &[&str]) {
    for output in outputs {
        let [port, three] =
            [ours, theirs].map(|wgsl| renumber(&expand(fragment_main(wgsl), output)));
        assert_eq!(port, three, "`{output}` differs\n--- port ---\n{ours}");
    }
}

/// The page's `physical()` helper: its base material under `configure`.
fn physical(configure: impl FnOnce(&mut MeshBasicNodeMaterial)) -> String {
    physical_seen_by(false, configure)
}

fn physical_seen_by(
    orthographic: bool,
    configure: impl FnOnce(&mut MeshBasicNodeMaterial),
) -> String {
    let mut material = MeshBasicNodeMaterial::physical(Color::from_hex(0xcc8844), 0.4, 0.5);
    configure(&mut material);
    let ctx = SetupContext {
        lights: vec![LightDesc {
            index: 0,
            kind: LightKind::Directional,
            spot: Default::default(),
            shadow_map: None,
        }],
        orthographic,
        ..SetupContext::default()
    };
    NodeBuilder::new()
        .build(&setup(&material, &ctx, None))
        .fragment_wgsl
}

fn anisotropic(material: &mut MeshBasicNodeMaterial) {
    material.anisotropy = 0.8;
    material.anisotropy_rotation = 0.5;
}

fn graph(node: NodeRef) -> String {
    let mut material = MeshBasicNodeMaterial::new();
    material.fragment_node = Some(node);
    NodeBuilder::new()
        .build(&setup(&material, &SetupContext::default(), None))
        .fragment_wgsl
}

const DIRECT: [&str; 2] = ["directDiffuse", "directSpecular"];

#[test]
fn anisotropic_direct_lobe_matches_three() {
    let ours = physical(anisotropic);
    assert_outputs(&ours, fixture!("anisotropic"), &DIRECT);
    assert_outputs(&ours, fixture!("anisotropic"), &["AlphaT"]);
    assert!(ours.contains("D_GGX_Anisotropic("), "{ours}");
}

#[test]
fn retroreflective_direct_lobe_matches_three() {
    let ours = physical(|m| m.retroreflectivity = 0.75);
    let theirs = fixture!("retroreflective");
    assert_outputs(&ours, theirs, &["Retroreflectivity"]);
    assert_outputs(&ours, theirs, &DIRECT);
}

/// `reflectView` follows the camera of the material being built, not the first
/// camera a material with the same normal was built for.
#[test]
fn reflected_view_follows_the_camera() {
    let retro = |m: &mut MeshBasicNodeMaterial| m.retroreflectivity = 0.75;
    let perspective = physical_seen_by(false, retro);
    let orthographic = physical_seen_by(true, retro);
    assert!(perspective.contains("v_positionViewDirection"));
    assert!(
        !orthographic.contains("v_positionViewDirection"),
        "{orthographic}"
    );
}

/// The three lobe switches together: the reflected lobe is anisotropic and
/// iridescent too.
#[test]
fn combined_direct_lobes_match_three() {
    let ours = physical(|m| {
        anisotropic(m);
        m.iridescence = 1.0;
        m.iridescence_ior = 1.5;
        m.iridescence_thickness_range = [100.0, 400.0];
        m.retroreflectivity = 0.75;
    });
    let theirs = fixture!("retroreflective_anisotropic_iridescent");
    assert_outputs(&ours, theirs, &DIRECT);
}

/// `useRetroreflection` is `retroreflectivity > 0 || retroreflectivityNode !==
/// null`: the node alone turns the lobe on and replaces the uniform.
#[test]
fn retroreflectivity_node_matches_three() {
    let ours = physical(|m| m.retroreflectivity_node = Some(uv().x()));
    let theirs = fixture!("retroreflectivity_node");
    assert_outputs(&ours, theirs, &["Retroreflectivity"]);
    assert_outputs(&ours, theirs, &DIRECT);
}

/// A material with neither switch keeps the isotropic lobe alone.
#[test]
fn lobes_are_off_by_default() {
    let ours = physical(|_| {});
    assert!(!ours.contains("Retroreflectivity"), "{ours}");
    assert!(!ours.contains("Anisotropic"), "{ours}");
}

#[test]
fn ggx_terms_match_three() {
    let (x, y) = (uv().x(), uv().y());
    let ours = graph(vec4_join(vec![
        d_ggx(x.clone(), y.clone()),
        v_ggx_smith_correlated(x, y, float(0.5)),
        float(0.0),
        float(1.0),
    ]));
    assert_outputs(&ours, fixture!("ggx_terms"), &["output.color"]);
    for function in ["D_GGX", "V_GGX_SmithCorrelated"] {
        let [port, three] = [&ours, fixture!("ggx_terms")].map(|wgsl| {
            let start = wgsl
                .find(&format!("fn {function} ("))
                .unwrap_or_else(|| panic!("no {function} in\n{wgsl}"));
            let body = &wgsl[start..start + wgsl[start..].find("\n}").unwrap()];
            let returned = body
                .lines()
                .find_map(|line| line.trim().strip_prefix("return "))
                .unwrap()
                .trim_end_matches(';');
            let value: String = words(returned)
                .into_iter()
                .map(|word| {
                    if is_temporary(word) {
                        expand(body, word)
                    } else {
                        word.to_string()
                    }
                })
                .collect();
            value
        });
        assert_eq!(port, three, "{function}");
    }
}

#[test]
fn dfg_lut_matches_three() {
    let ours = graph(vec4_join(vec![
        dfg_lut(uv().x(), uv().y()),
        float(0.0),
        float(1.0),
    ]));
    assert_outputs(&ours, fixture!("dfg_lut"), &["output.color"]);
}

#[test]
fn environment_brdf_matches_three() {
    let ours = graph(vec4_join(vec![
        environment_brdf(uv().y(), vec3(0.04, 0.5, 1.0), float(1.0), uv().x()),
        float(1.0),
    ]));
    assert_outputs(&ours, fixture!("environment_brdf"), &["output.color"]);
}

/// The page's `lightDirection`, `f0`, `f90` and `roughness`.
fn page_lobe() -> BrdfGgx {
    let light = vec3_join(vec![uv().x(), uv().y(), float(1.0)]).normalize();
    BrdfGgx::new(light, vec3(0.04, 0.5, 1.0), float(1.0), uv().x())
}

#[test]
fn brdf_ggx_matches_three() {
    let ours = graph(vec4_join(vec![brdf_ggx(page_lobe()), float(1.0)]));
    assert_outputs(&ours, fixture!("brdf_ggx"), &["output.color"]);
}

/// `normalView` and `viewDirection` replace the material's own.
#[test]
fn brdf_ggx_about_another_frame_matches_three() {
    let ours = graph(vec4_join(vec![
        brdf_ggx(BrdfGgx {
            normal_view: Some(vec3(0.0, 0.6, 0.8)),
            view_direction: Some(vec3(0.6, 0.0, 0.8)),
            ..page_lobe()
        }),
        float(1.0),
    ]));
    assert_outputs(&ours, fixture!("brdf_ggx_frame"), &["output.color"]);
}
