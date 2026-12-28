//! `VolumeNodeMaterial`'s WGSL against three.js r188's, node by node.
//!
//! The fixtures under `tests/fixtures/volume/` are three's own shaders, dumped
//! from the pages at the e2e frame by `tools/dump-webgpu.mjs`.
//!
//! The two generators differ in which subexpressions they name: three writes
//! `let nodeConstN` where the port assigns a `nodeVarN`, repeats a
//! declaration in each branch that reads it, and assigns
//! `shadowPositionWorld` once per read. So [`canonical`] puts every
//! intermediate name back into the expression that reads it, and what is
//! compared is the full expression of each statement that is left: the
//! accumulators, the values an `if` chooses, the control flow and the output.
//! Only the point at which an intermediate is evaluated is not compared.

use std::collections::{HashMap, HashSet};

use three_rs::lights::{LightKind, LtcPair};
use three_rs::materials::phong::{LightDesc, LightProjection, ShadowMap};
use three_rs::materials::transmission::OpaqueFrame;
use three_rs::materials::{
    setup, shadow_material, MeshBasicNodeMaterial, MeshStandardNodeMaterial, MrtContext,
    SetupContext, Side,
};
use three_rs::nodes::display::curl_noise;
use three_rs::nodes::node::SettableValue;
use three_rs::nodes::tsl::*;
use three_rs::nodes::velocity::velocity;
use three_rs::nodes::{mrt, ComputeFlow, NodeBuilder, Type};
use three_rs::textures::{CubeDepthTexture, DepthTexture};
use three_rs::{Color, Texture};

#[path = "../examples/webgpu_caustics.rs"]
#[allow(dead_code)]
mod webgpu_caustics;

#[path = "../examples/webgpu_volume_aurora.rs"]
#[allow(dead_code)]
mod webgpu_volume_aurora;

#[path = "../examples/webgpu_volume_fire.rs"]
#[allow(dead_code)]
mod webgpu_volume_fire;

#[path = "../examples/webgpu_volume_lighting.rs"]
#[allow(dead_code)]
mod webgpu_volume_lighting;

#[path = "../examples/webgpu_volume_caustics.rs"]
#[allow(dead_code)]
mod webgpu_volume_caustics;

#[path = "../examples/webgpu_volume_lighting_rectarea.rs"]
#[allow(dead_code)]
mod webgpu_volume_lighting_rectarea;

#[path = "../examples/webgpu_volume_lighting_traa.rs"]
#[allow(dead_code)]
mod webgpu_volume_lighting_traa;

use webgpu_volume_fire::{Fields, Uniforms, VolumeMaterials};

/// `X = value;`, `let X = value;` or `var X : T = value;`, for a plain name.
fn assignment(line: &str) -> Option<(&str, &str)> {
    let declared = line.strip_prefix("var ");
    let line = declared
        .or_else(|| line.strip_prefix("let "))
        .unwrap_or(line);
    let (mut name, value) = line.strip_suffix(';')?.split_once(" = ")?;
    if declared.is_some() {
        name = name.split_once(" : ")?.0;
    }
    name.chars()
        .all(|c| c.is_ascii_alphanumeric() || c == '_')
        .then_some((name, value))
}

/// Replace every identifier of `text` that is not a member access.
fn map_names(text: &str, mut f: impl FnMut(&str) -> Option<String>) -> String {
    let is_name = |c: char| c.is_ascii_alphanumeric() || c == '_';
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(start) = rest.find(is_name) {
        out.push_str(&rest[..start]);
        let len = rest[start..]
            .find(|c| !is_name(c))
            .unwrap_or(rest.len() - start);
        let name = &rest[start..start + len];
        match (!out.ends_with('.')).then(|| f(name)).flatten() {
            Some(new) => out.push_str(&new),
            None => out.push_str(name),
        }
        rest = &rest[start + len..];
    }
    out + rest
}

/// The names that stay: those assigned from themselves, assigned both in and
/// out of a loop, or read outside the block of the last assignment before.
fn stateful(lines: &[&str]) -> HashSet<String> {
    let mut kept = HashSet::new();
    let mut blocks: Vec<(usize, bool)> = vec![(0, false)];
    let mut opened = 0;
    let mut last: HashMap<String, (usize, bool)> = HashMap::new();
    for line in lines {
        if line.starts_with('}') {
            blocks.pop();
        }
        let assigned = assignment(line);
        map_names(assigned.map_or(*line, |(_, value)| value), |name| {
            if let Some((block, _)) = last.get(name) {
                if !blocks.iter().any(|(id, _)| id == block)
                    || assigned.is_some_and(|a| a.0 == name)
                {
                    kept.insert(name.to_string());
                }
            } else if assigned.is_some_and(|a| a.0 == name) {
                kept.insert(name.to_string());
            }
            None
        });
        if let Some((name, _)) = assigned {
            let here = *blocks.last().unwrap();
            if last.get(name).is_some_and(|(_, looped)| *looped != here.1) {
                kept.insert(name.to_string());
            }
            last.insert(name.to_string(), here);
        }
        if line.ends_with('{') {
            opened += 1;
            let looped = line.starts_with("for") || blocks.last().unwrap().1;
            blocks.push((opened, looped));
        }
    }
    kept
}

/// Apply the rule in the module comment, then number what is left in order of
/// appearance.
fn canonical(wgsl: &str) -> String {
    let lines: Vec<&str> = wgsl
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        // `var X : T;` says nothing its assignments do not.
        .filter(|line| !line.starts_with("var ") || line.contains(" = "))
        .collect();
    let kept = stateful(&lines);
    let mut values: HashMap<String, String> = HashMap::new();
    let mut out = Vec::new();
    for line in &lines {
        match assignment(line) {
            Some((name, value)) => {
                let value = map_names(value, |n| values.get(n).cloned());
                if kept.contains(name) {
                    out.push(format!("{name} = {value};"));
                } else {
                    values.insert(name.to_string(), value);
                }
            }
            None => out.push(map_names(line, |n| values.get(n).cloned())),
        }
    }

    let mut seen: HashMap<String, String> = HashMap::new();
    let mut counts: HashMap<&str, usize> = HashMap::new();
    let numbered = |name: &str, prefix: &str| {
        name.strip_prefix(prefix)
            .is_some_and(|n| !n.is_empty() && n.bytes().all(|c| c.is_ascii_digit()))
    };
    let mut rename = |name: &str| {
        let kind = if numbered(name, "nodeUniform") {
            "u"
        } else if numbered(name, "fn") {
            "fn"
        } else if kept.contains(name)
            && (name.starts_with("nodeVar")
                || name.ends_with("ingLight")
                || name.ends_with("RayLight"))
            && name != "outgoingLight"
        {
            "v"
        } else {
            return None;
        };
        Some(
            seen.entry(name.to_string())
                .or_insert_with(|| {
                    let n = counts.entry(kind).or_default();
                    *n += 1;
                    format!("{kind}{}", *n - 1)
                })
                .clone(),
        )
    };
    out.iter()
        .map(|line| {
            // `render.nodeUniformN` and `nodeUniformN_sampler` hold a number too.
            let line = line
                .replace(".nodeUniform", ". nodeUniform")
                .replace("_sampler", " _sampler");
            map_names(&line, &mut rename)
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// The lines of `wgsl` from the one starting with `from` up to and including
/// the first one after it starting with `to`.
fn section(wgsl: &str, from: &str, to: &str) -> String {
    let lines: Vec<&str> = wgsl.lines().collect();
    let start = lines
        .iter()
        .position(|l| l.trim_start().starts_with(from))
        .unwrap_or_else(|| panic!("no line starting {from:?}"));
    let end = start
        + lines[start..]
            .iter()
            .position(|l| l.trim_start().starts_with(to))
            .unwrap_or_else(|| panic!("no line starting {to:?} after {from:?}"));
    lines[start..=end].join("\n")
}

#[track_caller]
fn assert_same(generated: &str, three: &str, what: &str) {
    let (a, b) = (canonical(generated), canonical(three));
    if a == b {
        return;
    }
    let mut report = String::new();
    for (i, (left, right)) in a.lines().zip(b.lines()).enumerate() {
        if left != right {
            let same = left.bytes().zip(right.bytes()).take_while(|(a, b)| a == b);
            let from = same.count().saturating_sub(60);
            let near = |line: &str| line.chars().skip(from).take(200).collect::<String>();
            report.push_str(&format!(
                "line {} from {from}:\n  port : {}\n  three: {}\n",
                i + 1,
                near(left),
                near(right)
            ));
        }
    }
    if a.lines().count() != b.lines().count() {
        report.push_str(&format!(
            "line counts differ: port {} three {}\n",
            a.lines().count(),
            b.lines().count()
        ));
    }
    panic!("{what}: generated WGSL differs from three.js\n{report}");
}

/// Parse and validate a generated module the way wgpu will, so a binding or
/// builtin the generator gets wrong fails here rather than at pipeline
/// creation.
fn validate(wgsl: &str, what: &str) {
    use wgpu::naga;
    let module = naga::front::wgsl::parse_str(wgsl)
        .unwrap_or_else(|e| panic!("{what}: {}\n{wgsl}", e.emit_to_string(wgsl)));
    naga::valid::Validator::new(
        naga::valid::ValidationFlags::all(),
        naga::valid::Capabilities::empty(),
    )
    .validate(&module)
    .unwrap_or_else(|e| panic!("{what}: {e:?}\n{wgsl}"));
}

fn lighting_context() -> SetupContext {
    SetupContext {
        lights: vec![
            LightDesc {
                index: 0,
                kind: LightKind::Point,
                shadow_map: Some(ShadowMap::Cube(CubeDepthTexture::new(512))),
                color_node: None,
                projection: None,
                ies_map: None,
                probe_grid: None,
            },
            LightDesc {
                index: 1,
                kind: LightKind::Spot,
                shadow_map: Some(ShadowMap::Planar(DepthTexture::new())),
                color_node: None,
                projection: Some(LightProjection::Map(Texture::new(4, 4, None))),
                ies_map: None,
                probe_grid: None,
            },
        ],
        ..SetupContext::default()
    }
}

#[test]
fn volume_lighting_fragment_matches_three() {
    let noise = webgpu_volume_lighting::create_texture_3d();
    let (volume, _) = webgpu_volume_lighting::volumetric_material(&noise, &DepthTexture::new());
    let flow = setup(&volume, &lighting_context(), None);
    let program = NodeBuilder::new().build(&flow);
    let three = include_str!("fixtures/volume/lighting.fragment.wgsl");
    validate(&program.fragment_wgsl, "volume_lighting fragment");
    assert_same(
        &section(&program.fragment_wgsl, "// flow", "output.color"),
        &section(three, "// flow", "output.color"),
        "volume_lighting fragment flow",
    );
}

/// `VolumetricLightingModel.directRectArea()` for each of the page's three
/// `RectAreaLight`s, and `LTC_Evaluate_Volume` with the functions it calls.
#[test]
fn volume_lighting_rectarea_fragment_matches_three() {
    let noise = webgpu_volume_lighting_rectarea::create_texture_3d();
    let (volume, _) =
        webgpu_volume_lighting_rectarea::volumetric_material(&noise, &DepthTexture::new());
    let rect_area = |index| LightDesc {
        index,
        kind: LightKind::RectArea,
        shadow_map: None,
        color_node: None,
        projection: None,
        ies_map: None,
        probe_grid: None,
    };
    let ctx = SetupContext {
        lights: (0..3).map(rect_area).collect(),
        ltc: Some(LtcPair {
            ltc_1: Texture::new(4, 4, None),
            ltc_2: Texture::new(4, 4, None),
        }),
        ..SetupContext::default()
    };
    let program = NodeBuilder::new().build(&setup(&volume, &ctx, None));
    let three = include_str!("fixtures/volume/lighting_rectarea.fragment.wgsl");
    validate(&program.fragment_wgsl, "volume_lighting_rectarea fragment");
    assert_same(
        &section(&program.fragment_wgsl, "// flow", "output.color"),
        &section(three, "// flow", "output.color"),
        "volume_lighting_rectarea fragment flow",
    );
    for (what, from) in [
        (
            "LTC_EdgeVectorFormFactor",
            "( v1 : vec3<f32>, v2 : vec3<f32> )",
        ),
        ("LTC_ClippedSphereFormFactor", "( f : vec3<f32> )"),
        ("LTC_Evaluate_Volume", "( P : vec3<f32>, p0 : vec3<f32>"),
    ] {
        let body = |wgsl: &str| {
            let (_, rest) = wgsl.split_once(from).expect(what);
            let (_, rest) = rest.split_once('{').expect(what);
            let (body, _) = rest.split_once("\n}").expect(what);
            format!("{{\n{body}\n}}")
        };
        assert_same(&body(&program.fragment_wgsl), &body(three), what);
    }
}

/// A volume in an `output` + `velocity` pass, and the page's jittered start:
/// interleaved gradient noise at a pixel the frame moves.
#[test]
fn volume_lighting_traa_fragment_matches_three() {
    let noise = webgpu_volume_lighting_traa::create_texture_3d();
    let (volume, _) =
        webgpu_volume_lighting_traa::volumetric_material(&noise, &DepthTexture::new());
    let ctx = SetupContext {
        mrt: Some(MrtContext {
            node: Some(mrt(vec![
                ("output", output_property()),
                ("velocity", velocity()),
            ])),
            attachments: vec!["output".to_string(), "velocity".to_string()],
            // `velocityTexture.format = RGFormat`
            output_types: vec![Type::Vec4, Type::Vec2],
        }),
        ..lighting_context()
    };
    let program = NodeBuilder::new().build(&setup(&volume, &ctx, None));
    let three = include_str!("fixtures/volume/lighting_traa.fragment.wgsl");
    validate(&program.fragment_wgsl, "volume_lighting_traa fragment");
    assert_same(
        &section(&program.fragment_wgsl, "// flow", "output.m1"),
        &section(three, "// flow", "output.m1"),
        "volume_lighting_traa fragment flow",
    );
}

/// `webgpu_volume_lighting`'s fill, by the checksum `tests/nodes_texture_wgsl.rs`
/// uses: `( sum * 31 + byte ) >>> 0`, from the page's loop run under Node
/// against r188's `ImprovedNoise.js`.
#[test]
fn volume_lighting_data_matches_three() {
    let data = webgpu_volume_lighting::volume_data();
    let checksum = data.iter().fold(0u32, |sum, &b| {
        sum.wrapping_mul(31).wrapping_add(u32::from(b))
    });
    assert_eq!(checksum, 2_916_720_150);
}

/// `webgpu_volume_aurora`'s glow, which nothing lights, and the two surfaces
/// under it.
#[test]
fn volume_aurora_fragments_match_three() {
    let noise = Texture::new(256, 256, None);
    let (volume, _) = webgpu_volume_aurora::aurora_material(&noise);
    let (_reflection, lake) = webgpu_volume_aurora::lake_material(&noise);
    for (what, material, three) in [
        (
            "aurora",
            &volume,
            include_str!("fixtures/volume/aurora.fragment.wgsl"),
        ),
        (
            "aurora mountains",
            &webgpu_volume_aurora::mountain_material(),
            include_str!("fixtures/volume/aurora_mountains.fragment.wgsl"),
        ),
        (
            "aurora lake",
            &lake,
            include_str!("fixtures/volume/aurora_lake.fragment.wgsl"),
        ),
    ] {
        let flow = setup(material, &SetupContext::default(), None);
        let wgsl = NodeBuilder::new().build(&flow).fragment_wgsl;
        validate(&wgsl, what);
        // The port brackets `flipX()`'s subtraction.
        let flow = canonical(&section(&wgsl, "// flow", "output.color")).replace(
            "( 1.0 - ( fragCoord.xy / render. u1 ).x )",
            "1.0 - ( fragCoord.xy / render. u1 ).x",
        );
        let three = canonical(&section(three, "// flow", "output.color"));
        assert_same(&flow, &three, what);
    }
}

/// `createMountains()`, by a checksum over the bits of each `Float32Array`,
/// from the page's own function run under Node against r188.
#[test]
fn volume_aurora_mountains_match_three() {
    let geometry = webgpu_volume_aurora::create_mountains();
    for (name, three) in [("position", 1_479_519_694), ("normal", 977_526_540)] {
        let attribute = geometry.get_attribute(name).unwrap();
        let checksum = (0..attribute.count())
            .flat_map(|i| [attribute.get_x(i), attribute.get_y(i), attribute.get_z(i)])
            .fold(0u32, |sum, v| {
                sum.wrapping_mul(31).wrapping_add((v as f32).to_bits())
            });
        assert_eq!(checksum, three, "{name}");
    }
}

#[test]
fn volume_fire_curl_noise_matches_three() {
    let flow = webgpu_volume_fire::compute_curl_noise(&Uniforms::default(), &Fields::default());
    let wgsl = NodeBuilder::new().build_compute(&flow).wgsl;
    let three = include_str!("fixtures/volume/fire_curl_noise.compute.wgsl");
    validate(&wgsl, "fire curl noise");
    for (what, from) in [
        ("permute", "( x : vec4<f32> ) -> vec4<f32> {"),
        ("snoise", "( v : vec3<f32> ) -> f32 {"),
        ("snoiseVec3", "( x : vec3<f32> ) -> vec3<f32> {"),
    ] {
        let body = |wgsl: &str| {
            let (_, rest) = wgsl.split_once(from).expect(what);
            section(&format!("{{\n{rest}"), "{", "}")
        };
        assert_same(&body(&wgsl), &body(three), what);
    }
    // The port casts a held coordinate to the type it already has.
    let store = |wgsl: &str| wgsl.replace("vec3<u32>( nodeConst0 )", "nodeConst0");
    assert_same(
        &section(&store(&wgsl), "if ( instanceIndex", "textureStore"),
        &section(three, "if ( instanceIndex", "textureStore"),
        "fire curl noise main",
    );
}

/// `curlNoise` itself is what the page writes out by hand, for its own `e`.
#[test]
fn curl_noise_is_valid_wgsl() {
    let out = storage_f32(&[0.0; 3], Type::Vec3);
    let noise = curl_noise(vec3(0.1, 0.2, 0.3));
    let flow = ComputeFlow::new(vec![out.element(instance_index()).assign(noise)], 1);
    validate(
        &NodeBuilder::new().build_compute(&flow).wgsl,
        "curlNoise in a kernel",
    );
}

/// The page's two lights, the fire's own and then the key light, with the
/// transmitted shadow map of the latter if the material receives shadows.
fn fire_context(uniforms: &Uniforms) -> SetupContext {
    SetupContext {
        lights: vec![
            LightDesc {
                index: 0,
                kind: LightKind::Point,
                shadow_map: None,
                color_node: Some(webgpu_volume_fire::point_light_color(uniforms)),
                projection: None,
                ies_map: None,
                probe_grid: None,
            },
            LightDesc {
                index: 1,
                kind: LightKind::Spot,
                shadow_map: Some(ShadowMap::Transmitted {
                    map: Box::new(ShadowMap::Planar(DepthTexture::new())),
                    color: Texture::new(4, 4, None),
                }),
                color_node: None,
                projection: None,
                ies_map: None,
                probe_grid: None,
            },
        ],
        ..SetupContext::default()
    }
}

/// Put a transmitted shadow's terms side by side: three carries the light's
/// colour through them as a `vec4` and takes `.xyz` at the end, the port takes
/// it from the shadow (`docs/nodes.md` section 43). On the statements that
/// read one, widths and the brackets they add are left out.
fn without_transmitted_width(wgsl: &str) -> String {
    canonical(wgsl)
        .lines()
        .map(|line| {
            if !line.contains("mix( vec4<f32>( 1.0") {
                return line.to_string();
            }
            line.replace("vec4<f32>( 1.0, 1.0, 1.0, 1.0 )", "1.0")
                .replace("vec4<f32>", "")
                .replace("vec3<f32>", "")
                .replace(".xyz", "")
                .replace(", 1.0 )", " )")
                .replace(['(', ')', ' '], "")
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// Compare the flow up to the first line starting with `to`.
fn assert_fire_fragment(
    material: &MeshBasicNodeMaterial,
    ctx: &SetupContext,
    three: &str,
    to: &str,
) {
    let flow = setup(material, ctx, None);
    let wgsl = NodeBuilder::new().build(&flow).fragment_wgsl;
    validate(&wgsl, "volume_fire fragment");
    assert_same(
        &without_transmitted_width(&section(&wgsl, "// flow", to)),
        &without_transmitted_width(&section(three, "// flow", to)),
        "volume_fire fragment flow",
    );
}

/// Both states of the ping-pong, which read different textures through the
/// same graph.
#[test]
fn volume_fire_fragments_match_three() {
    let (uniforms, fields) = (Uniforms::default(), Fields::default());
    let steps = SettableValue::new(vec![16.0]);
    for current in [0, 1] {
        let materials = VolumeMaterials::new(&uniforms, &fields, current, &steps);
        assert_fire_fragment(
            &materials.volumetric,
            &fire_context(&uniforms),
            include_str!("fixtures/volume/fire.fragment.wgsl"),
            "output.color",
        );
        // `VolumeNodeMaterial` has no `colorNode`; the port's is the black
        // that a missing `color` reads as, whose alpha of 1 the shadow pass
        // would multiply in.
        let mut shadow = materials.shadow;
        shadow.color_node = None;
        assert_fire_fragment(
            &shadow_material(&shadow),
            &SetupContext::default(),
            include_str!("fixtures/volume/fire_shadow.fragment.wgsl"),
            "output.color",
        );
    }
}

/// The surfaces the fire lights: the other branch of the light's `colorNode`,
/// up to the diffuse term that reads it. What follows is the standard
/// material's own, which other fixtures cover.
#[test]
fn volume_fire_surfaces_match_three() {
    const POINT_LIGHT: &str = "directDiffuse = ( directDiffuse";
    let uniforms = Uniforms::default();
    let floor = MeshStandardNodeMaterial::standard(Color::from_hex(0x111115), 0.8, 0.0);
    assert_fire_fragment(
        &floor,
        &fire_context(&uniforms),
        include_str!("fixtures/volume/fire_floor.fragment.wgsl"),
        POINT_LIGHT,
    );
    let mut teapot = MeshStandardNodeMaterial::standard(Color::from_hex(0x000000), 1.0, 1.0);
    teapot.emissive_node = Some(webgpu_volume_fire::teapot_emissive(&uniforms));
    assert_fire_fragment(
        &teapot,
        &fire_context(&uniforms),
        include_str!("fixtures/volume/fire_teapot.fragment.wgsl"),
        POINT_LIGHT,
    );
}

/// The duck of `webgpu_volume_caustics`, from its two sides: drawn into the
/// shadow map, where its `castShadowNode` is the caustics, and drawn as glass
/// lit from behind by the same node. The glass is compared up to its emissive
/// colour. The lighting after it is the port's `MeshPhysicalNodeMaterial`,
/// which binds the specular intensity and the light's position twice each and
/// writes the multi-bounce occlusion's first product the other way round.
#[test]
fn volume_caustics_duck_matches_three() {
    let (duck, _) =
        webgpu_volume_caustics::duck_material(&webgpu_volume_caustics::load_caustic_map(), 0);
    let glass = SetupContext {
        lights: vec![LightDesc {
            index: 0,
            kind: LightKind::Spot,
            shadow_map: None,
            color_node: None,
            projection: None,
            ies_map: None,
            probe_grid: None,
        }],
        viewport_opaque_mip: Some(OpaqueFrame {
            texture: Texture::new(4, 4, None),
        }),
        ..SetupContext::default()
    };
    for (side, shadow, lit) in [
        (
            Side::Back,
            include_str!("fixtures/volume/caustics_shadow_back.fragment.wgsl"),
            include_str!("fixtures/volume/caustics_duck_back.fragment.wgsl"),
        ),
        (
            Side::Front,
            include_str!("fixtures/volume/caustics_shadow_front.fragment.wgsl"),
            include_str!("fixtures/volume/caustics_duck_front.fragment.wgsl"),
        ),
    ] {
        let mut duck = duck.clone();
        duck.side = side;
        assert_fire_fragment(&duck, &glass, lit, "directDiffuse =");
        let mut cast = shadow_material(&duck);
        cast.side = side;
        assert_fire_fragment(&cast, &SetupContext::default(), shadow, "output.color");
    }
}

/// The page's fog, with the caustics coming out of the transmitted shadow map
/// at each step.
#[test]
fn volume_caustics_fog_matches_three() {
    let noise = webgpu_volume_caustics::create_texture_3d();
    // The scene pass has four samples, and so has its depth.
    let depth = DepthTexture::new();
    depth.set_multisample(true);
    let (fog, _) = webgpu_volume_caustics::volumetric_material(&noise, &depth);
    let ctx = SetupContext {
        lights: vec![LightDesc {
            index: 0,
            kind: LightKind::Spot,
            shadow_map: Some(ShadowMap::Transmitted {
                map: Box::new(ShadowMap::Planar(DepthTexture::new())),
                color: Texture::new(4, 4, None),
            }),
            color_node: None,
            projection: None,
            ies_map: None,
            probe_grid: None,
        }],
        ..SetupContext::default()
    };
    assert_fire_fragment(
        &fog,
        &ctx,
        include_str!("fixtures/volume/caustics.fragment.wgsl"),
        "output.color",
    );
}

/// `webgpu_caustics`' duck as it is drawn into the shadow map: the caustics,
/// whose normal faces the light on both sides, at `castShadowPositionNode`.
#[test]
fn caustics_shadow_matches_three() {
    let (duck, _) = webgpu_caustics::duck_material(&webgpu_caustics::load_caustic_map());
    // `_shadowSide`: the faces drawn are the ones the material's pass does not.
    for (side, three) in [
        (
            Side::Back,
            include_str!("fixtures/caustics/shadow_front.fragment.wgsl"),
        ),
        (
            Side::Front,
            include_str!("fixtures/caustics/shadow_back.fragment.wgsl"),
        ),
    ] {
        let mut duck = duck.clone();
        duck.side = side;
        let cast = shadow_material(&duck);
        assert_fire_fragment(&cast, &SetupContext::default(), three, "output.color");

        let program = NodeBuilder::new().build(&setup(&cast, &SetupContext::default(), None));
        validate(&program.vertex_wgsl, "caustics shadow vertex");
        assert_same(
            &section(&program.vertex_wgsl, "// flow", "return varyings"),
            &section(
                include_str!("fixtures/caustics/shadow.vertex.wgsl"),
                "// flow",
                "return varyings",
            ),
            "caustics shadow vertex flow",
        );
    }
}
