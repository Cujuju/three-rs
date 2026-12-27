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
use std::rc::Rc;

use three_rs::lights::LightKind;
use three_rs::materials::phong::{LightDesc, ShadowMap};
use three_rs::materials::volume::VolumeNodeMaterial;
use three_rs::materials::{setup, MeshBasicNodeMaterial, SetupContext};
use three_rs::nodes::display::bayer16;
use three_rs::nodes::tsl::*;
use three_rs::nodes::{NodeBuilder, NodeRef, Type};
use three_rs::textures::{CubeDepthTexture, DepthTexture};
use three_rs::{Data3DTexture, MinFilter, Texture, TextureFilter};

/// `X = value;` or `let X = value;`, for a plain name.
fn assignment(line: &str) -> Option<(&str, &str)> {
    let line = line.strip_prefix("let ").unwrap_or(line);
    let (name, value) = line.strip_suffix(';')?.split_once(" = ")?;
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

/// `webgpu_volume_lighting`'s volume.
fn lighting_volume() -> MeshBasicNodeMaterial {
    let noise = Data3DTexture::new(vec![0; 8], 2, 2, 2, wgpu::TextureFormat::R8Unorm);
    noise.set_min_filter(MinFilter::Linear);
    noise.set_mag_filter(TextureFilter::Linear);
    let smoke_amount = uniform_value(Type::F32, vec![2.0]);
    let depth = DepthTexture::new();
    VolumeNodeMaterial {
        offset_node: Some(bayer16(screen_coordinate()).x()),
        scattering_anisotropy_node: Some(uniform_value(Type::F32, vec![0.0])),
        scattering_node: Some(Rc::new(move |position_ray: &NodeRef| {
            let time_scaled = vec3_join(vec![time(), float(0.0), time().mul(0.3)]);
            let noise = texture_3d(&noise, float(0.0));
            let sample_grain = |scale: f64, time_scale: f64| {
                let at = position_ray.add(time_scaled.mul(time_scale)).mul(scale);
                noise.sample(at.modulo(1.0)).x().add(0.5)
            };
            let density = sample_grain(0.1, 1.0)
                .mul(sample_grain(0.05, 1.0))
                .mul(sample_grain(0.02, 2.0));
            mix(1.0, density, smoke_amount.clone())
        })),
        depth_node: Some(depth_texture_sample(&depth, screen_uv())),
        ..VolumeNodeMaterial::default()
    }
    .build()
}

fn lighting_context() -> SetupContext {
    SetupContext {
        lights: vec![
            LightDesc {
                index: 0,
                kind: LightKind::Point,
                shadow_map: Some(ShadowMap::Cube(CubeDepthTexture::new(512))),
                color_node: None,
                map: None,
            },
            LightDesc {
                index: 1,
                kind: LightKind::Spot,
                shadow_map: Some(ShadowMap::Planar(DepthTexture::new())),
                color_node: None,
                map: Some(Texture::new(4, 4, None)),
            },
        ],
        ..SetupContext::default()
    }
}

#[test]
fn volume_lighting_fragment_matches_three() {
    let flow = setup(&lighting_volume(), &lighting_context(), None);
    let program = NodeBuilder::new().build(&flow);
    let three = include_str!("fixtures/volume/lighting.fragment.wgsl");
    validate(&program.fragment_wgsl, "volume_lighting fragment");
    assert_same(
        &section(&program.fragment_wgsl, "// flow", "output.color"),
        &section(three, "// flow", "output.color"),
        "volume_lighting fragment flow",
    );
}
