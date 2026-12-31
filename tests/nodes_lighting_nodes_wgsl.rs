//! The WGSL gate for `lights()`, `lighting_context()`, `shadow()` and
//! `point_shadow()` in a graph (issue #89), against three.js' own dumps at
//! 5f610f5 (`tests/fixtures/lighting_nodes/`, regenerated as
//! `tools/dump-pages/lighting_nodes.html` says).
//!
//! The whole fragment flow is compared after [`canonical`], the only transform
//! between the two texts: a temporary written and read once is read as its value,
//! generated names are numbered by first appearance, three's `NORMAL_`
//! sub-build is dropped (`docs/nodes.md` §8), and so are the writes named by
//! [`SHADOW_POSITION`] and [`UNREAD`].

use std::collections::HashMap;

use three_rs::lights::LightKind;
use three_rs::materials::phong::{LightDesc, ShadowMap};
use three_rs::materials::{setup, SetupContext};
use three_rs::nodes::lighting::LightingInputs;
use three_rs::nodes::NodeBuilder;
use three_rs::textures::DepthTexture;

#[path = "support/lighting_nodes.rs"]
mod page;

macro_rules! dump {
    ($file:literal) => {
        include_str!(concat!("fixtures/lighting_nodes/", $file, ".wgsl"))
    };
}

/// three's fragment modules, in the page's tile order.
const DUMPS: [&str; 8] = [
    dump!("m05_fragment_fragment_ShadowNode"),
    dump!("m09_fragment_fragment_PointShadowNode"),
    dump!("m11_fragment_fragment_LightingContext"),
    dump!("m13_fragment_fragment_LightingMaterial"),
    dump!("m14_fragment_fragment_LightsNoModel"),
    dump!("m16_fragment_fragment_LightsSelective"),
    dump!("m19_fragment_fragment_LightingEmissive"),
    dump!("m21_fragment_fragment_LightingBackdrop"),
];

/// How often a temporary's name appears when one read follows one write.
const WRITTEN_AND_READ: usize = 2;

/// A copy of a varying, which the port writes ahead of the light and three
/// ahead of its first read.
const SHADOW_POSITION: &str = "shadowPositionWorld = v_positionWorld;";

/// Accumulators three starts but no flow here reads.
const UNREAD: [&str; 2] = [
    "radiance = vec3<f32>( 0.0, 0.0, 0.0 );",
    "iblIrradiance = vec3<f32>( 0.0, 0.0, 0.0 );",
];

/// `write`, dropped from the comparison, still comes before any read.
#[track_caller]
fn assert_written_first(flow: &str, write: &str) {
    let name = write.split(' ').next().unwrap();
    if let Some(first) = flow.lines().find(|line| line.contains(name)) {
        assert_eq!(first.trim(), write);
    }
}

fn is_word(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_'
}

/// `text` with every whole word mapped by `f`.
fn map_words(text: &str, mut f: impl FnMut(&str) -> String) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(start) = rest.find(is_word) {
        out.push_str(&rest[..start]);
        rest = &rest[start..];
        let end = rest.find(|c| !is_word(c)).unwrap_or(rest.len());
        out.push_str(&f(&rest[..end]));
        rest = &rest[end..];
    }
    out + rest
}

/// `name = value;`, whatever declares it, when `name` is a builder's temporary.
fn temporary(line: &str) -> Option<(&str, &str)> {
    let line = line.trim_start_matches("let ").trim_start_matches("var ");
    let (target, value) = line.strip_suffix(';')?.split_once(" = ")?;
    let name = target.split(" : ").next()?;
    name.starts_with("nodeVar").then_some((name, value))
}

/// The fragment's `// flow` in the form both builders share.
fn canonical(wgsl: &str) -> String {
    let (_, flow) = wgsl.split_once("// flow").expect("a flow section");
    let flow = flow
        .replace(
            "NORMAL_normalView = normalViewGeometry;\n\tnormalView = NORMAL_normalView;",
            "normalView = normalViewGeometry;",
        )
        .replace('\r', "");
    // `let` or `var` is the builder's choice; the numbers stay disjoint.
    let flow = flow.replace("nodeConst", "nodeVarConst");
    let lines: Vec<&str> = flow
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with("//"))
        .filter(|line| *line != SHADOW_POSITION && !UNREAD.contains(line))
        .collect();
    assert_written_first(flow.trim(), SHADOW_POSITION);

    let mut uses: HashMap<String, usize> = HashMap::new();
    for line in &lines {
        map_words(line, |word| {
            *uses.entry(word.to_owned()).or_default() += 1;
            String::new()
        });
    }
    let mut values: HashMap<&str, String> = HashMap::new();
    let mut out: Vec<String> = Vec::new();
    for line in lines {
        let read = |text: &str| {
            map_words(text, |word| {
                values.get(word).cloned().unwrap_or_else(|| word.to_owned())
            })
        };
        match temporary(line) {
            Some((name, value)) if uses[name] == WRITTEN_AND_READ => {
                let value = read(value);
                values.insert(name, value);
            }
            Some((name, value)) => out.push(format!("{name} = {};", read(value))),
            None => out.push(read(line)),
        }
    }

    // `Output` and the attachment hold one value; the port reads it back.
    let output = out
        .iter()
        .find_map(|line| line.strip_prefix("Output = "))
        .map(|value| format!("output.color = {value}"));
    for line in &mut out {
        if Some(&*line) == output.as_ref() {
            *line = "output.color = Output;".to_owned();
        }
    }

    let mut names: HashMap<String, String> = HashMap::new();
    let mut counts: HashMap<&str, usize> = HashMap::new();
    map_words(&out.join("\n"), |word| {
        for kind in ["nodeUniform", "nodeVarying", "nodeVar"] {
            let Some(rest) = word.strip_prefix(kind) else {
                continue;
            };
            let sampler = if rest.ends_with("_sampler") {
                "_sampler"
            } else {
                ""
            };
            let key = word.trim_end_matches("_sampler").to_owned();
            let name = names.entry(key).or_insert_with(|| {
                let count = counts.entry(kind).or_default();
                *count += 1;
                format!("{kind}{}", *count - 1)
            });
            return format!("{name}{sampler}");
        }
        word.to_owned()
    })
}

/// What the renderer hands a tile's receiver.
fn context(scene_light: Option<u32>) -> SetupContext {
    SetupContext {
        lights: scene_light
            .iter()
            .map(|_| LightDesc {
                index: 0,
                kind: LightKind::Directional,
                spot: Default::default(),
                shadow_map: Some(ShadowMap::Planar(DepthTexture::new())),
            })
            .collect(),
        lighting: LightingInputs {
            scene_lights: scene_light.into_iter().collect(),
            receive_shadow: true,
            shadow_map_enabled: true,
            ..LightingInputs::default()
        },
        ..SetupContext::default()
    }
}

#[test]
fn lighting_nodes_match_three() {
    let mut failures = Vec::new();
    for (tile, three) in page::tiles().iter().zip(DUMPS) {
        let light = tile.scene_light.as_ref().map(|light| light.borrow().id);
        let program = NodeBuilder::new().build(&setup(&tile.material, &context(light), None));
        let (port, three) = (canonical(&program.fragment_wgsl), canonical(three));
        if port == three {
            continue;
        }
        let line = port
            .lines()
            .zip(three.lines())
            .take_while(|(port, three)| port == three)
            .count();
        let after = |text: &str| text.lines().skip(line).collect::<Vec<_>>().join("\n");
        failures.push(format!(
            "{} from line {line}:\n--- port ---\n{}\n--- three ---\n{}",
            tile.name,
            after(&port),
            after(&three)
        ));
    }
    assert!(failures.is_empty(), "{}", failures.join("\n\n"));
}

#[test]
fn standard_point_gate_contains_shadow_and_attenuation() {
    use three_rs::nodes::{BindingDesc, UniformSource};
    use three_rs::textures::CubeDepthTexture;
    use three_rs::{Color, MeshBasicNodeMaterial, PointLight};

    let _registration = PointLight::register_node(|light| {
        let lit = light.intensity().greater_than(0.0);
        vec![three_rs::nodes::tsl::if_then(lit, light.setup_builtin())]
    });
    let light = page::point(1.0);
    let mut ctx = context(Some(light.borrow().id));
    let desc = &mut ctx.lights[0];
    desc.kind = LightKind::Point;
    desc.spot.light = light.downgrade();
    let map_size = light
        .borrow()
        .light()
        .unwrap()
        .shadow
        .as_ref()
        .unwrap()
        .map_size
        .x;
    desc.shadow_map = Some(ShadowMap::Cube(CubeDepthTexture::new(map_size as u32)));
    let material = MeshBasicNodeMaterial::standard(Color::from_hex(0xffffff), 1.0, 0.0);
    let program = NodeBuilder::new().build(&setup(&material, &ctx, None));
    let uniform = |source| {
        program
            .groups
            .iter()
            .flatten()
            .find_map(|binding| {
                let BindingDesc::Uniforms { members, .. } = binding else {
                    return None;
                };
                members
                    .iter()
                    .find(|m| m.source == source)
                    .map(|m| format!("render.{} ", m.name))
            })
            .expect("missing render uniform")
    };
    let intensity = uniform(UniformSource::LightIntensity(0));
    let decay = uniform(UniformSource::LightDecay(0));
    let cutoff = uniform(UniformSource::LightCutoffDistance(0));
    let wgsl = &program.fragment_wgsl;
    let gate = wgsl
        .lines()
        .find(|line| line.trim_start().starts_with("if (") && line.contains(&intensity))
        .expect("intensity branch");
    let indent = &gate[..gate.len() - gate.trim_start().len()];
    let body = wgsl
        .split_once(gate)
        .unwrap()
        .1
        .split_once(&format!("\n{indent}}}"))
        .unwrap()
        .0;
    for operation in ["textureSampleCompare(", &decay, &cutoff] {
        assert!(body.contains(operation), "missing {operation} inside gate");
        assert_eq!(
            body.matches(operation).count(),
            wgsl.matches(operation).count(),
            "{operation} outside gate"
        );
    }
}

#[test]
fn registration_releases_captured_state() {
    use std::rc::Rc;
    use three_rs::PointLight;

    let state = Rc::new(three_rs::nodes::tsl::float(1.0));
    let weak = Rc::downgrade(&state);
    let registration = PointLight::register_node(move |_| vec![(*state).clone()]);
    assert!(weak.upgrade().is_some());
    drop(registration);
    assert!(weak.upgrade().is_none());
}
