//! `envMap` on Basic, Lambert and Phong, with each `combine`, against three.js'
//! own WGSL.
//!
//! `tests/fixtures/env_map_combine/<probe>.fragment.wgsl` is r188's fragment
//! shader for that probe of `tools/dump-pages/env_map_combine.html`:
//!
//! ```sh
//! node tools/dump-webgpu.mjs env_map_combine --html tools/dump-pages/env_map_combine.html
//! ```

use three_rs::lights::LightKind;
use three_rs::materials::phong::LightDesc;
use three_rs::materials::{setup, Combine, MeshBasicNodeMaterial, SetupContext};
use three_rs::nodes::NodeBuilder;
use three_rs::textures::{Image, Mapping};
use three_rs::{Color, CubeTexture, MinFilter, Texture, TextureFilter};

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

/// `main`'s statements, then the type of each texture and sampler, in the
/// order `main` first uses them.
fn canonical(wgsl: &str) -> String {
    let start = wgsl.find("// flow").expect("a flow");
    let end = start + wgsl[start..].find("return output;").expect("a return");
    let mut text = wgsl[start..end]
        .replace("// flow", "")
        .replace("// code", "")
        .replace("// result", "")
        .replace("let nodeConst", "nodeConst")
        // Three assigns `normalView` through its `NORMAL` sub-build's name.
        .replace("NORMAL_normalView = normalViewGeometry;", "")
        .replace("= NORMAL_normalView;", "= normalViewGeometry;");
    // The port zeroes each accumulator where it is first used, not up front.
    for name in [
        "indirectDiffuse",
        "indirectSpecular",
        "directDiffuse",
        "directSpecular",
        "irradiance",
    ] {
        text = text.replace(&format!("{name} = vec3<f32>( 0.0, 0.0, 0.0 );"), "");
    }
    text = text.replace("ambientOcclusion = 1.0;", "");
    let mut bindings: Vec<(usize, String)> = wgsl
        .lines()
        .filter_map(|line| {
            let (name, ty) = line.split_once("var ")?.1.split_once(" : ")?;
            let used = text.find(&format!("{name},"))?;
            (line.starts_with("@binding")).then(|| (used, format!("\n{name} : {ty}")))
        })
        .collect();
    bindings.sort();
    text.extend(bindings.into_iter().map(|(_, binding)| binding));
    let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
    let text = renumber(&text, &["nodeConst", "nodeVarying", "nodeVar"], "v");
    renumber(&text, &["nodeUniform"], "u")
}

fn cube(mapping: Mapping) -> Option<CubeTexture> {
    let cube = CubeTexture::new(vec![Image::rgba8(1, 1, vec![255; 4]); 6]);
    cube.set_mapping(mapping);
    Some(cube)
}

fn map() -> Option<Texture> {
    let map = Texture::new(4, 4, Some(vec![128; 64]));
    map.set_min_filter(MinFilter::Linear);
    map.set_mag_filter(TextureFilter::Linear);
    Some(map)
}

fn assert_matches(fixture: &str, material: &MeshBasicNodeMaterial, lit: bool) {
    let path = format!(
        "{}/tests/fixtures/env_map_combine/{fixture}.fragment.wgsl",
        env!("CARGO_MANIFEST_DIR")
    );
    let theirs = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path}: {e}"));
    let context = SetupContext {
        lights: lit.then(directional).into_iter().collect(),
        ..SetupContext::default()
    };
    let ours = NodeBuilder::new()
        .build(&setup(material, &context, None))
        .fragment_wgsl;
    assert_eq!(canonical(&ours), canonical(&theirs), "{fixture}\n{ours}");
}

fn directional() -> LightDesc {
    LightDesc {
        color_node: None,
        index: 0,
        projection: None,
        kind: LightKind::Directional,
        ies_map: None,
        shadow_map: None,
        probe_grid: None,
    }
}

#[test]
fn basic_multiplies_the_reflection() {
    let mut material = MeshBasicNodeMaterial::new();
    material.env_map = cube(Mapping::CubeReflection);
    assert_matches("basic_multiply", &material, false);
}

#[test]
fn basic_adds_the_refraction() {
    let mut material = MeshBasicNodeMaterial::new();
    material.env_map = cube(Mapping::CubeRefraction);
    material.combine = Combine::Add;
    material.specular_map = map();
    assert_matches("basic_refraction_add", &material, false);
}

#[test]
fn lambert_mixes_the_reflection() {
    let mut material = MeshBasicNodeMaterial::lambert(Color::from_hex(0xffffff));
    material.env_map = cube(Mapping::CubeReflection);
    material.combine = Combine::Mix;
    assert_matches("lambert_mix", &material, true);
}

#[test]
fn phong_multiplies_the_reflection() {
    let mut material = MeshBasicNodeMaterial::phong(Color::from_hex(0xffffff));
    material.env_map = cube(Mapping::CubeReflection);
    material.specular_map = map();
    assert_matches("phong_multiply", &material, true);
}
