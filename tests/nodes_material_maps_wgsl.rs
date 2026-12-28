//! The WGSL gate for the material maps and node inputs of issue #80, against
//! three.js' own dumps at 5f610f5 (`tests/fixtures/material_maps/`, verbatim
//! output of `tools/dump-webgpu.mjs`):
//!
//! ```sh
//! node tools/dump-webgpu.mjs material_maps \
//!   --html tools/dump-pages/material_maps.html \
//!   --out target/dumps/material_maps
//! ```
//!
//! Each case compares the whole `// flow` of `main`. The two compilers share
//! subexpressions differently (`docs/nodes.md` §8, "Usage-promoted temps"), so
//! [`canonical`] substitutes every temp assigned once into its uses on both
//! sides before `nodeUniformN` / `nodeVaryingN` / `nodeVarN` are renumbered by
//! first appearance. What is compared is the arithmetic and the order of the
//! named assignments, not where a temp is declared.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use three_rs::lights::LightKind;
use three_rs::materials::phong::{LightDesc, ShadowMap};
use three_rs::materials::shadow_material;
use three_rs::materials::transmission::OpaqueFrame;
use three_rs::materials::{setup, Combine, MeshBasicNodeMaterial, NormalMapType};
use three_rs::materials::{PhysicalNodes, SetupContext, Side};
use three_rs::math::Color;
use three_rs::nodes::tsl::{float, vec3};
use three_rs::nodes::NodeBuilder;
use three_rs::textures::{
    CubeTexture, DepthTexture, Image, Mapping, MinFilter, Texture, TextureFilter,
};
use three_rs::MeshMatcapNodeMaterial;

macro_rules! three {
    ($file:literal) => {
        include_str!(concat!("fixtures/material_maps/", $file, ".wgsl"))
    };
}

fn is_ident(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_'
}

/// Replace whole-identifier occurrences of `name`.
fn substitute(text: &str, name: &str, value: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find(name) {
        let (before, after) = (&rest[..at], &rest[at + name.len()..]);
        let whole = !before.ends_with(is_ident) && !after.starts_with(is_ident);
        out.push_str(before);
        out.push_str(if whole { value } else { name });
        rest = after;
    }
    out + rest
}

/// Renumber every `{prefix}N` by order of first appearance.
fn renumber(wgsl: &str, prefix: &str) -> String {
    let mut seen: HashMap<&str, usize> = HashMap::new();
    let mut out = String::with_capacity(wgsl.len());
    let mut rest = wgsl;
    while let Some(at) = rest.find(prefix) {
        let after = &rest[at + prefix.len()..];
        let digits =
            &after[..after.len() - after.trim_start_matches(|c: char| c.is_ascii_digit()).len()];
        out.push_str(&rest[..at]);
        out.push_str(prefix);
        if !digits.is_empty() {
            let next = seen.len();
            out.push_str(&seen.entry(digits).or_insert(next).to_string());
        }
        rest = &after[digits.len()..];
    }
    out + rest
}

/// `v * vec3<f32>( nodeVarN ) );` as `v * nodeVarN );`.
fn unwiden_scale(value: &str) -> String {
    match value.rsplit_once(" * vec3<f32>( nodeVar") {
        Some((head, tail)) => format!("{head} * nodeVar{}", tail.replacen(" ) ", " ", 1)),
        None => value.to_string(),
    }
}

/// Three writes `v.rgb = value` one component at a time; the port writes it as
/// `v = vec4<f32>( value, v.w )`.
fn collapse_rgb_writes(lines: &[String]) -> Vec<String> {
    let write = |line: &str, component: &str, index: usize| -> Option<(String, String)> {
        let (lhs, value) = line.split_once(" = ")?;
        let name = lhs.strip_suffix(component)?;
        let value = value.strip_suffix(&format!("[ {index} ];"))?;
        Some((name.to_string(), value.to_string()))
    };
    let mut out = Vec::new();
    let mut i = 0;
    while i < lines.len() {
        if let [x, y, z, ..] = &lines[i..] {
            let writes = (write(x, ".x", 0), write(y, ".y", 1), write(z, ".z", 2));
            if let (Some(x), Some(y), Some(z)) = writes {
                if x == y && x == z {
                    let (name, value) = x;
                    out.push(format!("{name} = vec4<f32>( {value}, {name}.w );"));
                    i += 3;
                    continue;
                }
            }
        }
        out.push(lines[i].clone());
        i += 1;
    }
    out
}

/// The lines of `main` from `// flow`, single-assignment temps inlined.
fn flow_lines(wgsl: &str) -> Vec<String> {
    let (_, flow) = wgsl.split_once("// flow").expect("a `// flow` block");
    // The sub-build prefixes name three's caches, not values (§8).
    let flow = flow.replace("NORMAL_", "").replace("VERTEX_", "");
    let mut lines: Vec<String> = flow
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with("//"))
        .filter(|l| *l != "normalView = normalView;")
        .filter(|l| *l != "v_modelViewProjection = v_modelViewProjection;")
        .map(str::to_string)
        .collect();

    let mut i = 0;
    while i < lines.len() {
        let line = lines[i].clone();
        let Some((lhs, value)) = line.split_once(" = ") else {
            i += 1;
            continue;
        };
        let name = lhs.trim_start_matches("let ");
        let is_temp = lhs.starts_with("let ")
            || name
                .strip_prefix("nodeVar")
                .is_some_and(|n| n.chars().all(|c| c.is_ascii_digit()));
        // `v = ..`, `v.x = ..` and `v[ i ] = ..` all count as writes.
        let writes = lines
            .iter()
            .filter(|l| {
                l.split_once(" = ").is_some_and(|(l, _)| {
                    l.trim_start_matches("let ")
                        .strip_prefix(name)
                        .is_some_and(|rest| !rest.starts_with(is_ident))
                })
            })
            .count();
        if !is_temp || writes != 1 {
            i += 1;
            continue;
        }
        let value = value.trim_end_matches(';').to_string();
        let name = name.to_string();
        lines.remove(i);
        for later in &mut lines[i..] {
            *later = substitute(later, &name, &value);
        }
    }

    collapse_rgb_writes(&lines)
        .into_iter()
        // `TangentUtils`' scalar scale of the bitangent, which the port widens.
        .map(|l| match l.strip_prefix("bitangentViewFrame = ") {
            Some(value) => format!("bitangentViewFrame = {}", unwiden_scale(value)),
            None => l,
        })
        .collect()
}

fn renumbered(text: &str) -> String {
    let mut out = text.to_string();
    // Longest prefix first: `nodeVarying` must not be renumbered as `nodeVar`.
    for prefix in ["nodeUniform", "nodeVarying", "nodeVar"] {
        out = renumber(&out, prefix);
    }
    out
}

/// The whole flow as one text, generated names renumbered.
fn canonical(wgsl: &str) -> String {
    let out = renumbered(&flow_lines(wgsl).join("\n"));
    // The port writes `output.color = Output`, three repeats the temp.
    let tail = out
        .lines()
        .find_map(|l| l.strip_prefix("Output = "))
        .map(|value| format!("output.color = {value}"));
    match tail {
        Some(tail) => out.replace(&tail, "output.color = Output;"),
        None => out,
    }
}

#[track_caller]
fn assert_same(port: &str, three: &str) {
    let (port, three) = (canonical(port), canonical(three));
    if port == three {
        return;
    }
    let report: String = port
        .lines()
        .zip(three.lines())
        .enumerate()
        .filter(|(_, (left, right))| left != right)
        .map(|(i, (left, right))| format!("line {}:\n  port : {left}\n  three: {right}\n", i + 1))
        .collect();
    panic!(
        "generated WGSL differs from three.js 5f610f5 ({} against {} lines)\n{report}",
        port.lines().count(),
        three.lines().count()
    );
}

/// The properties [`writes`] lets a build compute twice.
const REPEATED: [&str; 5] = [
    "ambientOcclusion",
    "normalView",
    "normalWorld",
    "singleScatteringDielectric",
    "multiScatteringDielectric",
];

/// Every write to each named property, in order, each renumbered on its own.
/// `NodeBuilder`s that reach the physical lobes in a different order interleave
/// writes to unrelated properties differently; the values must not change.
///
/// The port keeps the direct lobes' scattering terms in properties of their
/// own and, in some builds, computes one of [`REPEATED`] twice from the same
/// inputs. The first reads as three's shared pair, the second as one
/// computation. Order between properties is left to the pixel tests.
fn writes(wgsl: &str) -> BTreeMap<String, Vec<String>> {
    let mut out: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for line in flow_lines(wgsl) {
        let line = substitute(&line, "singleScattering", "singleScatteringDielectric");
        let line = substitute(&line, "multiScattering", "multiScatteringDielectric");
        let Some((name, value)) = line.split_once(" = ") else {
            continue;
        };
        if name.starts_with("nodeVar") || name.starts_with("output") {
            continue;
        }
        out.entry(name.to_string())
            .or_default()
            .push(renumbered(value));
    }
    for name in REPEATED {
        if let Some(values) = out.get_mut(name) {
            let half = values.len() / 2;
            if values.len() % 2 == 0 && values[..half] == values[half..] {
                values.truncate(half);
            }
        }
    }
    out
}

#[track_caller]
fn assert_same_writes(port: &str, three: &str) {
    let (port, three) = (writes(port), writes(three));
    let names: BTreeSet<&String> = port.keys().chain(three.keys()).collect();
    let report: String = names
        .into_iter()
        .filter(|name| port.get(*name) != three.get(*name))
        .map(|name| {
            format!(
                "{name}:\n  port : {:#?}\n  three: {:#?}\n",
                port.get(name),
                three.get(name)
            )
        })
        .collect();
    assert!(
        report.is_empty(),
        "writes differ from three.js 5f610f5\n{report}"
    );
}

fn map() -> Texture {
    let texture = Texture::data_rgba8(4, 4, vec![128; 4 * 4 * 4]);
    texture.set_min_filter(MinFilter::Linear);
    texture.set_mag_filter(TextureFilter::Linear);
    texture
}

fn cube(mapping: Mapping) -> CubeTexture {
    let texture = CubeTexture::new(vec![Image::rgba8(4, 4, vec![0; 4 * 4 * 4]); 6]);
    texture.set_mapping(mapping);
    texture
}

fn white() -> Color {
    Color::new(1.0, 1.0, 1.0)
}

/// The page's one directional light, or none.
fn context(lit: bool) -> SetupContext {
    SetupContext {
        lights: lit
            .then_some(LightDesc {
                index: 0,
                kind: LightKind::Directional,
                spot: Default::default(),
                shadow_map: None,
            })
            .into_iter()
            .collect(),
        ..SetupContext::default()
    }
}

#[track_caller]
fn gate(material: &MeshBasicNodeMaterial, lit: bool, three: &str) {
    let program = NodeBuilder::new().build(&setup(material, &context(lit), None));
    assert_same(&program.fragment_wgsl, three);
}

#[track_caller]
fn gate_writes(material: &MeshBasicNodeMaterial, three: &str) {
    let program = NodeBuilder::new().build(&setup(material, &context(true), None));
    assert_same_writes(&program.fragment_wgsl, three);
}

#[test]
fn basic_light_map() {
    let mut material = MeshBasicNodeMaterial::new();
    material.light_map = Some(map());
    material.ao_map = Some(map());
    gate(
        &material,
        false,
        three!("m01_fragment_fragment_BasicLightMap"),
    );
}

#[test]
fn basic_refraction_env_map_added() {
    let mut material = MeshBasicNodeMaterial::new();
    material.env_map = Some(cube(Mapping::CubeRefraction));
    material.combine = Combine::Add;
    material.specular_map = Some(map());
    gate(
        &material,
        false,
        three!("m06_fragment_fragment_BasicEnvAdd"),
    );
}

#[test]
fn lambert_env_map_mixed_with_light_map() {
    let mut material = MeshBasicNodeMaterial::lambert(white());
    material.env_map = Some(cube(Mapping::CubeReflection));
    material.combine = Combine::Mix;
    material.light_map = Some(map());
    gate(
        &material,
        true,
        three!("m08_fragment_fragment_LambertEnvMix"),
    );
}

fn phong_maps() -> MeshBasicNodeMaterial {
    let mut material = MeshBasicNodeMaterial::phong(white());
    material.env_map = Some(cube(Mapping::CubeReflection));
    material.specular_map = Some(map());
    material.light_map = Some(map());
    material.displacement_map = Some(map());
    material
}

#[test]
fn phong_maps_fragment() {
    gate(
        &phong_maps(),
        true,
        three!("m10_fragment_fragment_PhongMaps"),
    );
}

#[test]
fn phong_displacement_vertex() {
    let program = NodeBuilder::new().build(&setup(&phong_maps(), &context(true), None));
    assert_same(&program.vertex_wgsl, three!("m09_vertex_vertex_PhongMaps"));
}

#[test]
fn phong_light_map_without_lights() {
    let mut material = MeshBasicNodeMaterial::phong(white());
    material.light_map = Some(map());
    gate(
        &material,
        false,
        three!("m12_fragment_fragment_PhongLightMapOnly"),
    );
}

#[test]
fn toon_light_map() {
    let mut material = MeshBasicNodeMaterial::toon(white(), None);
    material.light_map = Some(map());
    gate(
        &material,
        true,
        three!("m14_fragment_fragment_ToonLightMap"),
    );
}

#[test]
fn standard_light_map() {
    let mut material = MeshBasicNodeMaterial::standard(white(), 1.0, 0.0);
    material.light_map = Some(map());
    material.ao_map = Some(map());
    gate_writes(&material, three!("m16_fragment_fragment_StandardLightMap"));
}

#[test]
fn matcap() {
    gate(
        &MeshMatcapNodeMaterial::matcap(Some(map())),
        false,
        three!("m18_fragment_fragment_Matcap"),
    );
    gate(
        &MeshMatcapNodeMaterial::matcap(None),
        false,
        three!("m20_fragment_fragment_MatcapDefault"),
    );
}

#[test]
fn normal_object_space() {
    let mut material = MeshBasicNodeMaterial::normal();
    material.normal_map = Some(map());
    material.normal_map_type = NormalMapType::ObjectSpace;
    gate(
        &material,
        false,
        three!("m22_fragment_fragment_NormalObjectSpace"),
    );
}

#[test]
fn normal_two_channel() {
    let rg = map();
    rg.set_format(wgpu::TextureFormat::Rg8Unorm);
    let mut material = MeshBasicNodeMaterial::normal();
    material.normal_map = Some(rg);
    gate(&material, false, three!("m24_fragment_fragment_NormalRG"));
}

/// BC5 and EAC RG11 sample as a `vec4`, and three unpacks both like RG.
#[test]
fn normal_two_channel_compressed() {
    use wgpu::TextureFormat as F;
    for format in [F::Bc5RgUnorm, F::EacRg11Unorm] {
        let packed = map();
        packed.set_format(format);
        let mut material = MeshBasicNodeMaterial::normal();
        material.normal_map = Some(packed);
        gate(&material, false, three!("m41_fragment_fragment_NormalBC5"));
    }
}

/// `builder.isFlatShading()` without `flatShading`.
#[test]
fn geometry_without_normals_shades_flat() {
    let mut material = MeshBasicNodeMaterial::new();
    material.env_map = Some(cube(Mapping::CubeReflection));
    let ctx = SetupContext {
        geometry_missing_normal: true,
        ..context(false)
    };
    let program = NodeBuilder::new().build(&setup(&material, &ctx, None));
    assert_same(
        &program.fragment_wgsl,
        three!("m43_fragment_fragment_BasicEnvNoNormals"),
    );
}

#[test]
fn clearcoat_normal_flat_double_sided() {
    let mut material = MeshBasicNodeMaterial::physical(white(), 1.0, 0.0);
    material.clearcoat = 1.0;
    material.clearcoat_normal_map = Some(map());
    material.flat_shading = true;
    material.side = Side::Double;
    gate_writes(
        &material,
        three!("m45_fragment_fragment_ClearcoatFlatDouble"),
    );
}

/// A coat with no map of its own takes the geometry's normal, whichever kind
/// of geometry the thread built first.
#[test]
fn unmapped_clearcoat_follows_the_geometry() {
    let build = |geometry_missing_normal: bool| {
        let mut material = MeshBasicNodeMaterial::physical(white(), 1.0, 0.0);
        material.clearcoat = 1.0;
        let ctx = SetupContext {
            geometry_missing_normal,
            ..context(true)
        };
        writes(
            &NodeBuilder::new()
                .build(&setup(&material, &ctx, None))
                .fragment_wgsl,
        )
    };
    let on_new_thread = |order: [bool; 2]| {
        std::thread::spawn(move || order.map(build))
            .join()
            .expect("the build thread")
    };
    let [smooth, flat] = on_new_thread([false, true]);
    let [flat_first, smooth_second] = on_new_thread([true, false]);
    assert_eq!(smooth, smooth_second);
    assert_eq!(flat, flat_first);
    assert!(flat.contains_key("normalFlat"), "{flat:#?}");
    assert!(!smooth.contains_key("normalFlat"), "{smooth:#?}");
}

/// The reflection reads the view direction, which the projection picks: a
/// program is the same whichever projection the thread built first.
#[test]
fn env_map_program_follows_the_projection() {
    let build = |orthographic: bool| {
        let mut material = MeshBasicNodeMaterial::new();
        material.env_map = Some(cube(Mapping::CubeReflection));
        let ctx = SetupContext {
            orthographic,
            ..context(false)
        };
        let program = NodeBuilder::new().build(&setup(&material, &ctx, None));
        canonical(&program.fragment_wgsl)
    };
    // A thread has its own accessor caches.
    let on_new_thread = |order: [bool; 2]| {
        std::thread::spawn(move || order.map(build))
            .join()
            .expect("the build thread")
    };
    let [perspective, orthographic] = on_new_thread([false, true]);
    let [orthographic_first, perspective_second] = on_new_thread([true, false]);
    assert_eq!(orthographic, orthographic_first);
    assert_eq!(perspective, perspective_second);
    let constant = "positionViewDirection = vec3<f32>( 0.0, 0.0, 1.0 );";
    assert!(orthographic.contains(constant), "{orthographic}");
    assert!(!perspective.contains(constant), "{perspective}");
}

#[test]
fn normal_flat_double_sided() {
    let mut material = MeshBasicNodeMaterial::normal();
    material.normal_map = Some(map());
    material.flat_shading = true;
    material.side = Side::Double;
    gate(
        &material,
        false,
        three!("m26_fragment_fragment_NormalFlatDouble"),
    );
}

#[test]
fn physical_maps() {
    let mut material = MeshBasicNodeMaterial::physical(white(), 1.0, 0.0);
    material.sheen = 1.0;
    material.sheen_color_map = Some(map());
    material.sheen_roughness_map = Some(map());
    material.diffuse_roughness = 0.5;
    material.diffuse_roughness_map = Some(map());
    material.specular_intensity_map = Some(map());
    gate_writes(&material, three!("m28_fragment_fragment_PhysicalMaps"));
}

#[test]
fn physical_node_inputs() {
    let mut material = MeshBasicNodeMaterial::physical(white(), 1.0, 0.0);
    material.physical_nodes = PhysicalNodes {
        ior: Some(float(1.4)),
        specular_intensity: Some(float(0.9)),
        specular_color: Some(vec3(0.8, 0.7, 0.6)),
        diffuse_roughness: Some(float(0.3)),
        clearcoat: Some(float(0.5)),
        clearcoat_roughness: Some(float(0.25)),
        clearcoat_normal: Some(vec3(0.0, 0.0, 1.0)),
        sheen: Some(vec3(0.1, 0.2, 0.3)),
        sheen_roughness: Some(float(0.35)),
        iridescence: Some(float(0.45)),
        iridescence_ior: Some(float(1.6)),
        iridescence_thickness: Some(float(250.0)),
        ..PhysicalNodes::default()
    };
    material.ao_node = Some(float(0.75));
    gate_writes(&material, three!("m30_fragment_fragment_PhysicalNodes"));
}

#[test]
fn dispersion() {
    let mut material = MeshBasicNodeMaterial::physical(white(), 1.0, 0.0);
    material.dispersion = 5.0;
    material.physical_nodes = PhysicalNodes {
        transmission: Some(float(0.95)),
        thickness: Some(float(0.15)),
        attenuation_distance: Some(float(3.0)),
        attenuation_color: Some(vec3(0.9, 0.8, 0.7)),
        ..PhysicalNodes::default()
    };
    let ctx = SetupContext {
        viewport_opaque_mip: Some(OpaqueFrame {
            texture: Texture::render_target(800, 500, wgpu::TextureFormat::Rgba16Float),
        }),
        ..context(true)
    };
    let program = NodeBuilder::new().build(&setup(&material, &ctx, None));
    assert_same_writes(
        &program.fragment_wgsl,
        three!("m32_fragment_fragment_Dispersion"),
    );

    // Each channel's own index of refraction, ray and attenuation. The two
    // `mix( .. )` reads of the opaque copy lay `textureBicubicLevel` out
    // differently (`docs/nodes.md` §96), so those compare by what they keep.
    let dispersed = |wgsl: &str| {
        let lines = flow_lines(wgsl);
        // Ahead of the loop: the light and transmittance accumulators.
        let start = lines.iter().position(|l| l.starts_with("for (")).unwrap() - 2;
        let end = start + lines[start..].iter().position(|l| l == "}").unwrap();
        let kept: Vec<String> = lines[start..=end + 1]
            .iter()
            .map(|l| match (l.find("mix( "), l.rfind(" )")) {
                (Some(from), Some(to)) => format!("{}<opaque copy>{}", &l[..from], &l[to..]),
                _ => l.clone(),
            })
            .collect();
        renumbered(&kept.join("\n"))
    };
    let three = dispersed(three!("m32_fragment_fragment_Dispersion"));
    assert_eq!(three.matches("<opaque copy>").count(), 2, "{three}");
    assert!(three.contains("Dispersion * 0.025"), "{three}");
    assert_eq!(dispersed(&program.fragment_wgsl), three);
}

#[test]
fn displaced_caster() {
    let mut source = MeshBasicNodeMaterial::lambert(white());
    source.displacement_map = Some(map());
    source.shadow_side = Some(Side::Front);
    let caster = shadow_material(&source);
    assert_eq!(caster.side, Side::Front);

    let program = NodeBuilder::new().build(&setup(&caster, &SetupContext::default(), None));
    assert_same(
        &program.vertex_wgsl,
        three!("m33_vertex_vertex_ShadowMaterial"),
    );
    assert_same(
        &program.fragment_wgsl,
        three!("m34_fragment_fragment_ShadowMaterial"),
    );

    let ctx = SetupContext {
        lights: vec![LightDesc {
            index: 0,
            kind: LightKind::Directional,
            spot: Default::default(),
            shadow_map: Some(ShadowMap::Planar(DepthTexture::new())),
        }],
        ..SetupContext::default()
    };
    let receiver = NodeBuilder::new().build(&setup(&source, &ctx, None));
    assert_same_writes(
        &receiver.vertex_wgsl,
        three!("m35_vertex_vertex_DisplacedCaster"),
    );
}

/// A lit material in a scene with no lights is black plus its emissive colour,
/// not its diffuse colour.
#[test]
fn lit_materials_without_lights() {
    gate(
        &MeshBasicNodeMaterial::standard(white(), 1.0, 0.0),
        false,
        three!("m38_fragment_fragment_StandardUnlit"),
    );
    gate(
        &MeshBasicNodeMaterial::phong(white()),
        false,
        three!("m40_fragment_fragment_PhongUnlit"),
    );
}
