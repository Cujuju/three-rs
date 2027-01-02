//! Normal maps and flat shading against three.js' own WGSL.
//!
//! `tests/fixtures/normal_maps/<probe>.fragment.wgsl` is r188's fragment
//! shader for that probe of `tools/dump-pages/normal_maps.html`:
//!
//! ```sh
//! node tools/dump-webgpu.mjs normal_maps --html tools/dump-pages/normal_maps.html
//! ```

use three_rs::materials::{setup, MeshBasicNodeMaterial, NormalMapType, SetupContext, Side};
use three_rs::nodes::NodeBuilder;
use three_rs::{MinFilter, Texture, TextureFilter};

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

/// `main`'s statements.
fn canonical(wgsl: &str) -> String {
    let start = wgsl.find("// flow").expect("a flow");
    let end = start + wgsl[start..].find("return output;").expect("a return");
    let text = wgsl[start..end]
        .lines()
        .filter(|line| !line.trim_start().starts_with("//"))
        .flat_map(str::split_whitespace)
        .collect::<Vec<_>>()
        .join(" ")
        .replace("let nodeConst", "nodeConst")
        // Three assigns `normalView` through its `NORMAL` sub-build's name.
        .replace(
            "NORMAL_normalView = normalViewGeometry; normalView = NORMAL_normalView;",
            "normalView = normalViewGeometry;",
        );
    let text = renumber(&text, &["nodeConst", "nodeVarying", "nodeVar"], "v");
    let text = renumber(&text, &["fn"], "f");
    renumber(&text, &["nodeUniform"], "u").replace("; ", ";\n")
}

fn map() -> Texture {
    let map = Texture::new(4, 4, Some(vec![128; 64]));
    map.set_min_filter(MinFilter::Linear);
    map.set_mag_filter(TextureFilter::Linear);
    map
}

fn assert_matches(fixture: &str, material: &MeshBasicNodeMaterial, context: &SetupContext) {
    let path = format!(
        "{}/tests/fixtures/normal_maps/{fixture}.fragment.wgsl",
        env!("CARGO_MANIFEST_DIR")
    );
    let theirs = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path}: {e}"));
    let ours = NodeBuilder::new()
        .build(&setup(material, context, None))
        .fragment_wgsl;
    assert_eq!(canonical(&ours), canonical(&theirs), "{fixture}\n{ours}");
}

fn with_map(map: Texture) -> MeshBasicNodeMaterial {
    let mut material = MeshBasicNodeMaterial::normal();
    material.normal_map = Some(map);
    material
}

fn linear(format: wgpu::TextureFormat, data: Vec<u8>) -> Texture {
    let map = Texture::new(4, 4, Some(data));
    map.set_format(format);
    map.set_min_filter(MinFilter::Linear);
    map.set_mag_filter(TextureFilter::Linear);
    map
}

#[test]
fn an_object_space_map_is_turned_with_the_object() {
    let context = SetupContext::default();
    let mut material = with_map(map());
    material.normal_map_type = NormalMapType::ObjectSpace;
    assert_matches("object_space", &material, &context);
    material.side = Side::Double;
    assert_matches("object_space_double", &material, &context);
}

#[test]
fn a_two_channel_map_derives_z() {
    let context = SetupContext::default();
    let rg = linear(wgpu::TextureFormat::Rg8Unorm, vec![128; 32]);
    assert_matches("rg", &with_map(rg), &context);
    let bc5 = linear(wgpu::TextureFormat::Bc5RgUnorm, vec![0; 16]);
    assert_matches("bc5", &with_map(bc5), &context);
}

#[test]
fn a_geometry_without_normals_is_flat() {
    let context = SetupContext {
        geometry_missing_normal: true,
        ..SetupContext::default()
    };
    assert_matches("no_normals", &MeshBasicNodeMaterial::normal(), &context);
}

#[test]
fn a_flat_normal_map_is_read_in_the_flat_frame() {
    let mut material = MeshBasicNodeMaterial::normal();
    material.normal_map = Some(map());
    material.flat_shading = true;
    material.side = Side::Double;
    assert_matches("flat_double", &material, &SetupContext::default());
}
