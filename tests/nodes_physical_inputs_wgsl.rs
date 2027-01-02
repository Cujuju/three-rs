//! `MeshPhysicalMaterial`'s maps and node inputs, and `aoNode` and
//! `shininessNode`, against three.js' own WGSL.
//!
//! `tests/fixtures/physical_inputs/<probe>.fragment.wgsl` is r188's fragment
//! shader for that probe of `tools/dump-pages/physical_inputs.html`:
//!
//! ```sh
//! node tools/dump-webgpu.mjs physical_inputs --html tools/dump-pages/physical_inputs.html
//! ```

use three_rs::lights::LightKind;
use three_rs::materials::phong::LightDesc;
use three_rs::materials::transmission::OpaqueFrame;
use three_rs::materials::{setup, MeshBasicNodeMaterial, SetupContext};
use three_rs::nodes::tsl::{float, vec2, vec3};
use three_rs::nodes::NodeBuilder;
use three_rs::{Color, MinFilter, Texture, TextureFilter};

/// Renames every `{prefix}{digits}` by order of first appearance.
fn renumber(text: &str, prefixes: &[&str], to: &str) -> String {
    let mut names: Vec<&str> = Vec::new();
    let mut out = String::new();
    let mut rest = text;
    while let Some(c) = rest.chars().next() {
        let name = prefixes.iter().find_map(|prefix| {
            let digits = rest.strip_prefix(prefix)?;
            let digits = digits.bytes().take_while(u8::is_ascii_digit).count();
            (digits > 0).then(|| &rest[..prefix.len() + digits])
        });
        let Some(name) = name else {
            out.push(c);
            rest = &rest[c.len_utf8()..];
            continue;
        };
        let index = names.iter().position(|n| *n == name).unwrap_or_else(|| {
            names.push(name);
            names.len() - 1
        });
        out.push_str(&format!("{to}{index}"));
        rest = &rest[name.len()..];
    }
    out
}

/// What each input sets: `main` down to the emissive colour, then the coat's
/// normal, which the lighting model assigns later.
fn inputs(wgsl: &str) -> String {
    let start = wgsl.find("// flow").expect("a flow");
    let end = start + wgsl[start..].find("EmissiveColor =").expect("an emissive");
    let coat = wgsl[end..]
        .lines()
        .filter(|line| line.contains("clearcoatNormalView = "));
    let text = wgsl[start..end]
        .lines()
        .filter(|line| !line.trim_start().starts_with("//"))
        .chain(coat)
        .flat_map(str::split_whitespace)
        .collect::<Vec<_>>()
        .join(" ")
        .replace("let nodeConst", "nodeConst")
        // Three assigns `normalView` through its `NORMAL` sub-build's name.
        .replace("NORMAL_normalView = normalViewGeometry; ", "")
        .replace("= NORMAL_normalView;", "= normalViewGeometry;");
    let text = renumber(&text, &["nodeConst", "nodeVarying", "nodeVar"], "v");
    renumber(&text, &["nodeUniform"], "u").replace("; ", ";\n")
}

/// The specular light a direct light adds, every temp spelled out.
fn direct_specular(wgsl: &str) -> String {
    let main = &wgsl[wgsl.find("// flow").expect("a flow")..];
    let mut temps: Vec<(&str, String)> = Vec::new();
    let spell = |value: &str, temps: &[(&str, String)]| {
        let mut out = String::new();
        for token in value.split_inclusive(|c: char| !c.is_ascii_alphanumeric()) {
            let name = token.trim_end_matches(|c: char| !c.is_ascii_alphanumeric());
            match temps.iter().rev().find(|(temp, _)| *temp == name) {
                Some((_, value)) => {
                    out.push_str(value);
                    out.push_str(&token[name.len()..]);
                }
                None => out.push_str(token),
            }
        }
        out
    };
    for line in main.lines() {
        let Some((name, value)) = line.trim().split_once(" = ") else {
            continue;
        };
        let value = spell(value.trim_end_matches(';'), &temps);
        let name = name.trim_start_matches("let ");
        if name == "directSpecular" && value.starts_with("( directSpecular +") {
            return renumber(&renumber(&value, &["nodeUniform"], "u"), &["fn"], "f");
        }
        if name.starts_with("nodeConst") || name.starts_with("nodeVar") {
            temps.push((name, value));
        }
    }
    panic!("no direct specular in\n{wgsl}");
}

fn map() -> Option<Texture> {
    let map = Texture::new(4, 4, Some(vec![128; 64]));
    map.set_min_filter(MinFilter::Linear);
    map.set_mag_filter(TextureFilter::Linear);
    Some(map)
}

fn physical() -> MeshBasicNodeMaterial {
    MeshBasicNodeMaterial::physical(Color::from_hex(0xffffff), 1.0, 0.0)
}

/// This port's fragment shader for `material`, and three's.
fn shaders(fixture: &str, material: &MeshBasicNodeMaterial) -> (String, String) {
    let path = format!(
        "{}/tests/fixtures/physical_inputs/{fixture}.fragment.wgsl",
        env!("CARGO_MANIFEST_DIR")
    );
    let theirs = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path}: {e}"));
    let context = SetupContext {
        lights: vec![LightDesc {
            color_node: None,
            index: 0,
            projection: None,
            kind: LightKind::Directional,
            ies_map: None,
            shadow_map: None,
            probe_grid: None,
        }],
        viewport_opaque_mip: Some(OpaqueFrame {
            texture: map().expect("a texture"),
        }),
        ..SetupContext::default()
    };
    let ours = NodeBuilder::new()
        .build(&setup(material, &context, None))
        .fragment_wgsl;
    (ours, theirs)
}

fn assert_matches(fixture: &str, material: &MeshBasicNodeMaterial) {
    let (ours, theirs) = shaders(fixture, material);
    assert_eq!(inputs(&ours), inputs(&theirs), "{fixture}\n{ours}");
}

#[test]
fn maps() {
    let mut material = physical();
    material.sheen = 1.0;
    material.sheen_color_map = map();
    material.sheen_roughness_map = map();
    material.diffuse_roughness = 0.5;
    material.diffuse_roughness_map = map();
    material.specular_intensity_map = map();
    assert_matches("maps", &material);
}

#[test]
fn nodes() {
    let mut material = physical();
    material.ior_node = Some(float(1.4));
    material.specular_intensity_node = Some(float(0.9));
    material.specular_color_node = Some(vec3(0.8, 0.7, 0.6));
    material.diffuse_roughness_node = Some(float(0.3));
    material.clearcoat_node = Some(float(0.5));
    material.clearcoat_normal_node = Some(vec3(0.0, 0.0, 1.0));
    material.sheen_node = Some(vec3(0.1, 0.2, 0.3));
    material.sheen_roughness_node = Some(float(0.35));
    material.iridescence_node = Some(float(0.45));
    material.iridescence_ior_node = Some(float(1.6));
    material.iridescence_thickness_node = Some(float(250.0));
    material.ao_node = Some(float(0.75));
    assert_matches("nodes", &material);
}

#[test]
fn volume_nodes() {
    let mut material = physical();
    material.transmission_node = Some(float(0.95));
    material.thickness_node = Some(float(0.15));
    material.attenuation_distance_node = Some(float(3.0));
    material.attenuation_color_node = Some(vec3(0.9, 0.8, 0.7));
    assert_matches("volume", &material);
}

fn anisotropic() -> MeshBasicNodeMaterial {
    let mut material = physical();
    material.anisotropy_node = Some(vec2(0.3, 0.4));
    material
}

#[test]
fn anisotropy_node() {
    assert_matches("anisotropy", &anisotropic());
}

/// `BRDF_GGX`'s `USE_ANISOTROPY` branch, and the mirrored lobe through it.
#[test]
fn a_direct_light_stretches_the_highlight() {
    let (ours, theirs) = shaders("anisotropy", &anisotropic());
    assert!(theirs.contains("dot( AnisotropyT, positionViewDirection )"));
    assert_eq!(direct_specular(&ours), direct_specular(&theirs));

    let mut retro = anisotropic();
    retro.retroreflectivity_node = Some(float(0.5));
    let (ours, theirs) = shaders("anisotropy_retro", &retro);
    assert_eq!(direct_specular(&ours), direct_specular(&theirs));
}

#[test]
fn phong_nodes() {
    let mut material = MeshBasicNodeMaterial::phong(Color::from_hex(0xffffff));
    material.shininess_node = Some(float(12.0));
    material.ao_node = Some(float(0.75));
    assert_matches("phong", &material);
}
